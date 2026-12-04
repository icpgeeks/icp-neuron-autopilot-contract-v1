use contract_canister_api::types::{
    events::{VoteDecisionEntry, VoteDecisionFact},
    storage::{FallbackVote, ProcessingError},
};

use crate::{
    components::{governance::proposals as wire, Environment},
    handlers::runs::{batch::BatchBudget, processor::ProcessingResult, requests::model_error},
    model::{
        run_data::*,
        runs::{decision_entry_size, PreparedVoteDecision, VoteInput},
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
        Some(RunPosition::PrepareActions { after_ballot }) => *after_ballot,
        _ => return Ok(ProcessingResult::Stale),
    };
    let inputs = read_state(|state| {
        state.get_model().get_vote_inputs(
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
                update.finish_vote_preparation();
            })
        })
        .map_err(|error| model_error(env, error))?;
        return Ok(ProcessingResult::Continue);
    }

    let mut budget = BatchBudget::new(&env.settings);
    let mut next_request_id = card.counts.requests;
    let mut next_after = after;
    let mut decisions = Vec::new();
    for input in inputs {
        let key = (input.proposal_id, input.neuron_id);
        if input.ballot.connect_event_id.is_none() || input.ballot.decision.is_some() {
            // Excluded ballots and previously decided rows still consume a bounded cursor step.
            if !budget.take(1, 0) {
                break;
            }
            next_after = Some(key);
            continue;
        }
        let mut entry = read_state(|state| {
            let model = state.get_model();
            VoteDecisionEntry {
                proposal_id: input.proposal_id,
                neuron_id: input.neuron_id,
                connect_event_id: input
                    .ballot
                    .connect_event_id
                    .expect("Voting ballot has no Connect event"),
                proposal_source: model
                    .get_run_proposal_source(checkpoint.run_id, input.proposal_id),
                ballot_source: Some(input.first_source),
                reward_status: input.proposal.as_ref().map(|p| p.reward_status),
                deadline_timestamp_seconds: input
                    .proposal
                    .as_ref()
                    .and_then(|p| p.deadline_timestamp_seconds),
                known_vote: input.ballot.known_vote(),
                known_weight: input.ballot.known_weight(),
                ballot_conflict: input.ballot.has_conflict,
                proposal_conflict: input.proposal.as_ref().is_some_and(|p| p.has_conflict),
                proposal_conflict_issue_event_id: input
                    .proposal
                    .as_ref()
                    .and_then(|p| p.conflict_issue_event_id),
                issue_event_id: input
                    .ballot
                    .conflict_issue
                    .or(input.ballot.unknown_vote_issue)
                    .and_then(|id| model.get_run_issue_event(checkpoint.run_id, id)),
                fallback: card.fallback_vote,
                fallback_window_millis: card.fallback_window_millis,
                decided_at: now,
                outcome: VoteDecisionFact::MissingProposal,
            }
        });
        let prepared = prepare_vote(
            input,
            now,
            card.fallback_window_millis,
            card.fallback_vote,
            next_request_id,
        );
        entry.outcome = vote_fact(
            &prepared
                .ballot
                .decision
                .as_ref()
                .expect("Prepared vote lacks a decision")
                .outcome,
        );
        let records = if prepared.request.is_some() { 4 } else { 1 };
        let bytes = prepared.write_size(checkpoint.run_id) + decision_entry_size(&entry) + 96;
        if !budget.take(records, bytes) {
            break;
        }
        if prepared.request.is_some() {
            next_request_id = next_request_id
                .checked_add(1)
                .expect("Request ID exhausted");
        }
        decisions.push((prepared, entry));
        next_after = Some(key);
    }
    if budget.is_empty() {
        return Err(model_error(
            env,
            "A vote decision exceeds the local batch limit",
        ));
    }
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            update.save_vote_decisions(decisions, next_after);
            assert!(
                update.metadata_size() <= env.settings.processing_batch_metadata_max_bytes / 2,
                "Run metadata exceeds its reserved batch budget"
            );
        })
    })
    .map_err(|error| model_error(env, error))?;
    Ok(ProcessingResult::Continue)
}

fn prepare_vote(
    input: VoteInput,
    now: u64,
    fallback_window_millis: u64,
    vote: FallbackVote,
    request_id: u64,
) -> PreparedVoteDecision {
    let mut request = None;
    let outcome = match decide_vote(&input, now, fallback_window_millis) {
        Ok(deadline_timestamp_seconds) => {
            request = Some(RequestRecord {
                created_at: now,
                kind: RequestKind::RegisterVote {
                    neuron_id: input.neuron_id,
                    proposal_id: input.proposal_id,
                    vote,
                    deadline_timestamp_seconds,
                },
                state: RequestState::Prepared,
                last_issue: None,
                uncertain_effect: None,
                events: Default::default(),
            });
            VoteDecision::Required { request_id }
        }
        Err(outcome) => outcome,
    };
    let mut ballot = input.ballot;
    ballot.decision = Some(BallotDecision { time: now, outcome });
    PreparedVoteDecision {
        proposal_id: input.proposal_id,
        neuron_id: input.neuron_id,
        ballot,
        request,
    }
}

fn decide_vote(
    input: &VoteInput,
    now: u64,
    fallback_window_millis: u64,
) -> Result<Option<u64>, VoteDecision> {
    if matches!(
        input.ballot.known_vote(),
        Some(wire::VOTE_YES | wire::VOTE_NO)
    ) {
        return Err(VoteDecision::NotRequired(VoteSkipReason::AlreadyVoted));
    }
    if input.ballot.is_known_zero() {
        return Err(VoteDecision::NotRequired(VoteSkipReason::ZeroVotingPower));
    }
    let proposal = input
        .proposal
        .as_ref()
        .ok_or(VoteDecision::Unavailable(VoteDataIssue::MissingProposal))?;
    if proposal.reward_status != wire::ACCEPT_VOTES {
        return Err(VoteDecision::Unavailable(VoteDataIssue::InvalidProposal));
    }
    if let Some(deadline) = proposal.deadline_timestamp_seconds {
        // Keep subsecond precision, including equality at the deadline and fallback boundary.
        let deadline_millis = u128::from(deadline) * 1000;
        let now = u128::from(now);
        if deadline_millis <= now {
            return Err(VoteDecision::NotRequired(VoteSkipReason::DeadlinePassed));
        }
        if deadline_millis - now > u128::from(fallback_window_millis) {
            return Err(VoteDecision::NotRequired(
                VoteSkipReason::OutsideFallbackWindow,
            ));
        }
    }
    Ok(proposal.deadline_timestamp_seconds)
}

fn vote_fact(decision: &VoteDecision) -> VoteDecisionFact {
    match decision {
        VoteDecision::Required { request_id } => VoteDecisionFact::RegisterVote {
            request_id: *request_id,
            attempt: 1,
        },
        VoteDecision::NotRequired(VoteSkipReason::AlreadyVoted) => VoteDecisionFact::AlreadyVoted,
        VoteDecision::NotRequired(VoteSkipReason::ZeroVotingPower) => {
            VoteDecisionFact::ZeroVotingPower
        }
        VoteDecision::NotRequired(VoteSkipReason::DeadlinePassed) => {
            VoteDecisionFact::DeadlinePassed
        }
        VoteDecision::NotRequired(VoteSkipReason::OutsideFallbackWindow) => {
            VoteDecisionFact::OutsideFallbackWindow
        }
        VoteDecision::Unavailable(VoteDataIssue::MissingProposal) => {
            VoteDecisionFact::MissingProposal
        }
        VoteDecision::Unavailable(VoteDataIssue::InvalidProposal) => {
            VoteDecisionFact::InvalidProposal
        }
    }
}

#[cfg(test)]
mod tests;
