use contract_canister_api::types::{
    events::{RefreshDecisionEntry, RefreshDecisionFact, RefreshThreshold},
    storage::ProcessingError,
};

use crate::{
    components::Environment,
    handlers::runs::{batch::BatchBudget, processor::ProcessingResult, requests::model_error},
    model::{
        run_data::*,
        runs::{decision_entry_size, PreparedRefreshDecision},
    },
    mutate_state, read_state,
};

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
) -> Result<ProcessingResult, ProcessingError> {
    let card = read_state(|state| state.get_model().get_active_run())
        .filter(|card| card.checkpoint() == Some(checkpoint));
    let Some(card) = card else {
        return Ok(ProcessingResult::Stale);
    };
    let after = match card.work.as_ref().map(|work| &work.position) {
        Some(RunPosition::PrepareRefresh { after_neuron }) => *after_neuron,
        _ => return Ok(ProcessingResult::Stale),
    };
    let inputs = read_state(|state| {
        state.get_model().get_refresh_inputs(
            checkpoint.run_id,
            after,
            env.settings.processing_batch_max_records,
            env.settings.processing_batch_max_bytes,
        )
    });
    let now = env.time.get_current_unix_epoch_time_millis();
    if inputs.is_empty() {
        mutate_state(|state| {
            state.get_model_mut().update_run(now, checkpoint, |update| {
                update.finish_refresh_preparation();
            })
        })
        .map_err(|error| model_error(env, error))?;
        return Ok(ProcessingResult::Continue);
    }
    let mut budget = BatchBudget::new(&env.settings);
    let mut next_request_id = card.counts.requests;
    let mut next_after = after;
    let mut decisions = Vec::new();
    for (neuron_id, connect_event_id, observed) in inputs {
        // An absent NNS row has no observation timestamp or read request to cite.
        let mut neuron = observed.unwrap_or_else(|| NeuronRecord {
            connect_event_id: Some(connect_event_id),
            ..Default::default()
        });
        if neuron.connect_event_id != Some(connect_event_id) {
            return Err(model_error(env, "Connected neuron changed during the run"));
        }
        if neuron.refresh_decision.is_some() {
            if !budget.take(1, 0) {
                break;
            }
            next_after = Some(neuron_id);
            continue;
        }
        let decision = decide_refresh(env, &card, &neuron, now, next_request_id)
            .map_err(|error| model_error(env, error))?;
        let request =
            matches!(decision.outcome, RefreshDecisionOutcome::Required { .. }).then(|| {
                RequestRecord {
                    created_at: now,
                    kind: RequestKind::RefreshVotingPower { neuron_id },
                    state: RequestState::Prepared,
                    last_issue: None,
                    uncertain_effect: None,
                    events: Default::default(),
                }
            });
        let entry = refresh_entry(&card, neuron_id, connect_event_id, &neuron, &decision);
        neuron.refresh_decision = Some(decision);
        let prepared = PreparedRefreshDecision {
            neuron_id,
            neuron,
            request,
        };
        let bytes = prepared.write_size(checkpoint.run_id) + decision_entry_size(&entry) + 96;
        if !budget.take(if prepared.request.is_some() { 4 } else { 1 }, bytes) {
            break;
        }
        if prepared.request.is_some() {
            next_request_id = next_request_id
                .checked_add(1)
                .expect("Request ID exhausted");
        }
        decisions.push((prepared, entry));
        next_after = Some(neuron_id);
    }
    if budget.is_empty() {
        return Err(model_error(
            env,
            "A refresh decision exceeds the local batch limit",
        ));
    }
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            update.save_refresh_decisions(decisions, next_after);
            assert!(
                update.metadata_size() <= env.settings.processing_batch_metadata_max_bytes / 2,
                "Run metadata exceeds its reserved batch budget"
            );
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

const PERMYRIAD_SCALE: u64 = 10_000;

fn decide_refresh(
    env: &Environment,
    card: &RunCard,
    neuron: &NeuronRecord,
    now: u64,
    request_id: u64,
) -> Result<RefreshDecision, &'static str> {
    let mut has_direct_authority = None;
    let outcome = if !neuron.found_in_neuron_page {
        RefreshDecisionOutcome::Unavailable(RefreshDataIssue::MissingFullRecord)
    } else if let Some(issue_id) = neuron.permission_lost_issue {
        RefreshDecisionOutcome::Unavailable(RefreshDataIssue::PermissionLost { issue_id })
    } else if let Some(full) = &neuron.full {
        let authorized = full.has_authority(env.ic.get_canister());
        has_direct_authority = Some(authorized);
        if !authorized {
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::NoDirectAuthority)
        } else if !full.has_valid_timestamp_at(now) {
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::InvalidRefreshTimestamp)
        } else {
            match card.voting_power_rules {
                VotingPowerRules::Loaded {
                    start_reducing_after_seconds,
                    ..
                } => {
                    assert!(
                        (1..=PERMYRIAD_SCALE).contains(&card.refresh_window_permyriad),
                        "Invalid refresh window"
                    );
                    let period = u128::from(start_reducing_after_seconds) * 1000;
                    let refreshed = u128::from(
                        full.voting_power_refreshed_timestamp_seconds
                            .expect("Valid timestamp"),
                    ) * 1000;
                    let remaining = (refreshed + period).saturating_sub(u128::from(now));
                    if remaining
                        <= allowed_remaining(
                            start_reducing_after_seconds,
                            card.refresh_window_permyriad,
                        )
                    {
                        RefreshDecisionOutcome::Required { request_id }
                    } else {
                        RefreshDecisionOutcome::NotRequired(RefreshSkipReason::OutsideRefreshWindow)
                    }
                }
                VotingPowerRules::Unavailable { .. } => {
                    RefreshDecisionOutcome::Required { request_id }
                }
                VotingPowerRules::NotRequired
                | VotingPowerRules::NotLoaded
                | VotingPowerRules::Loading => {
                    return Err("Refresh candidate has no final voting power rules");
                }
            }
        }
    } else {
        RefreshDecisionOutcome::Unavailable(RefreshDataIssue::MissingFullRecord)
    };
    Ok(RefreshDecision {
        time: now,
        has_direct_authority,
        outcome,
    })
}

fn allowed_remaining(period_seconds: u64, window_permyriad: u64) -> u128 {
    u128::from(period_seconds) * 1000 * u128::from(window_permyriad) / u128::from(PERMYRIAD_SCALE)
}

fn refresh_entry(
    card: &RunCard,
    neuron_id: u64,
    connect_event_id: u64,
    neuron: &NeuronRecord,
    decision: &RefreshDecision,
) -> RefreshDecisionEntry {
    let period = match card.voting_power_rules {
        VotingPowerRules::Loaded {
            start_reducing_after_seconds,
            ..
        } => Some(start_reducing_after_seconds),
        _ => None,
    };
    let (neuron_source, issue_event_id) = read_state(|state| {
        let model = state.get_model();
        (
            model.get_run_neuron_source(card.identity.id, neuron_id),
            neuron
                .permission_lost_issue
                .and_then(|id| model.get_run_issue_event(card.identity.id, id)),
        )
    });
    RefreshDecisionEntry {
        neuron_id,
        connect_event_id,
        neuron_source,
        rules_event_id: card.rules_event_id,
        issue_event_id,
        neuron_discovery_source: if neuron.full.is_none() {
            neuron.discovery_source
        } else {
            None
        },
        found_in_neuron_page: neuron.found_in_neuron_page,
        found_in_ballot: neuron.found_in_ballot,
        refreshed_at_seconds: neuron
            .full
            .as_ref()
            .and_then(|full| full.voting_power_refreshed_timestamp_seconds),
        has_direct_authority: decision.has_direct_authority,
        start_reducing_after_seconds: period,
        refresh_window_permyriad: card.refresh_window_permyriad,
        allowed_remaining: period.map(|seconds| {
            let millis = allowed_remaining(seconds, card.refresh_window_permyriad);
            RefreshThreshold {
                seconds: (millis / 1000) as u64,
                millis: (millis % 1000) as u16,
            }
        }),
        decided_at: decision.time,
        outcome: match &decision.outcome {
            RefreshDecisionOutcome::Required { request_id } => {
                RefreshDecisionFact::RefreshVotingPower {
                    request_id: *request_id,
                    attempt: 1,
                }
            }
            RefreshDecisionOutcome::NotRequired(RefreshSkipReason::OutsideRefreshWindow) => {
                RefreshDecisionFact::OutsideRefreshWindow
            }
            RefreshDecisionOutcome::NotApplicable => RefreshDecisionFact::NotApplicable,
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::MissingFullRecord) => {
                RefreshDecisionFact::MissingFullRecord
            }
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::InvalidRefreshTimestamp) => {
                RefreshDecisionFact::InvalidRefreshTimestamp
            }
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::NoDirectAuthority) => {
                RefreshDecisionFact::NoDirectAuthority
            }
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::PermissionLost { .. }) => {
                RefreshDecisionFact::PermissionLost
            }
        },
    }
}

#[cfg(test)]
mod tests;
