use contract_canister_api::types::events::ReadRequestParameters;
use contract_canister_api::types::storage::ProcessingError;

use crate::{
    components::{governance::economics::NetworkEconomics, Environment},
    handlers::runs::{
        processor::ProcessingResult,
        requests::{execute_read, model_error, ReadOutcome},
    },
    model::{run_data::*, runs::RunUpdate},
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
    let request = match card.work.as_ref().map(|work| &work.position) {
        Some(RunPosition::LoadVotingPowerRules { request, .. }) => *request,
        _ => return Ok(ProcessingResult::Stale),
    };
    let now = env.time.get_current_unix_epoch_time_millis();
    let Some(request) = request else {
        // Input application counts eligible Connected rows after voting has settled.
        let has_candidate = card.counts.eligible_neurons != 0;
        mutate_state(|state| {
            state.get_model_mut().update_run(now, checkpoint, |update| {
                if has_candidate {
                    let request = update.prepare_read(now, ReadRequestParameters::VotingPowerRules);
                    update.save_input_position(RunPosition::LoadVotingPowerRules {
                        request: Some(request),
                        after_neuron: None,
                    });
                } else {
                    advance_to_refresh(update, VotingPowerRules::NotRequired);
                }
            })
        })
        .map_err(|error| model_error(env, error))?;
        return Ok(ProcessingResult::Continue);
    };

    match execute_read::<NetworkEconomics>(env, checkpoint, request).await? {
        ReadOutcome::Stale => Ok(ProcessingResult::Stale),
        ReadOutcome::Retry {
            checkpoint,
            request,
            retry_at,
        } => {
            let now = env.time.get_current_unix_epoch_time_millis();
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    update.save_input_position(RunPosition::LoadVotingPowerRules {
                        request: Some(request),
                        after_neuron: None,
                    });
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Schedule {
                scheduled_time: retry_at,
            })
        }
        ReadOutcome::Succeeded { checkpoint, value } => {
            let now = env.time.get_current_unix_epoch_time_millis();
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    let rules = match value.start_reducing_after_seconds() {
                        Ok(start_reducing_after_seconds) => VotingPowerRules::Loaded {
                            fetched_at: now,
                            source_attempt: (request.request_id, request.attempt),
                            start_reducing_after_seconds,
                        },
                        Err(message) => {
                            let issue_id = update.append_run_issue(
                                RunIssue {
                                    time: now,
                                    scope: IssueScope::Request {
                                        request_id: request.request_id,
                                        attempt: Some(request.attempt),
                                    },
                                    source_attempt: Some((request.request_id, request.attempt)),
                                    reject_code: None,
                                    governance_error_type: None,
                                    message: message.to_owned(),
                                    truncated: false,
                                },
                                env.settings.error_message_max_bytes,
                            );
                            VotingPowerRules::Unavailable { issue_id }
                        }
                    };
                    advance_to_refresh(update, rules);
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Continue)
        }
        ReadOutcome::Failed {
            checkpoint,
            issue_id,
            ..
        } => {
            let now = env.time.get_current_unix_epoch_time_millis();
            mutate_state(|state| {
                state.get_model_mut().update_run(now, checkpoint, |update| {
                    advance_to_refresh(update, VotingPowerRules::Unavailable { issue_id });
                })
            })
            .map_err(|error| model_error(env, error))?;
            Ok(ProcessingResult::Continue)
        }
    }
}

fn advance_to_refresh(update: &mut RunUpdate<'_>, rules: VotingPowerRules) {
    update.resolve_rules(rules);
    update.set_input_position(RunPosition::PrepareRefresh { after_neuron: None });
}
