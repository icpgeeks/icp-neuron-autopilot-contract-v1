use contract_canister_api::types::{events::IgnoredReplyReason, storage::ProcessingError};

use crate::{
    components::{
        governance::{
            actions as wire,
            call::{FailureKind, GovernanceFailure},
        },
        Environment,
    },
    model::run_data::*,
    mutate_state,
};

use super::requests::{failure_outcome, model_error, received_reply, retry_at};

enum FailureSource {
    Transport(FailureKind),
    Governance,
}

struct ActionFailure {
    source: FailureSource,
    sent: bool,
    effect_unknown: bool,
    retryable: bool,
    skip: Option<RequestSkipReason>,
    issue: RunIssue,
}

pub fn apply_reply(
    env: &Environment,
    run_id: u64,
    part: ActionPart,
    attempt: RequestAttempt,
    kind: &RequestKind,
    result: Result<wire::Response, GovernanceFailure>,
    stop_requested: bool,
) -> Result<bool, ProcessingError> {
    let now = env.time.get_current_unix_epoch_time_millis();
    let received = received_reply(&result);
    let failure = classify_reply(env, part, attempt, kind, result, now);
    let cycles_shortage = failure.as_ref().is_some_and(|failure| {
        matches!(
            &failure.source,
            FailureSource::Transport(FailureKind::InsufficientCycles),
        )
    });
    mutate_state(|state| {
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.identity.id == run_id)
        else {
            if received {
                model.record_ignored_reply(now, run_id, attempt, IgnoredReplyReason::RunClosed);
            }
            return Ok(false);
        };
        let Some(work) = card
            .work
            .as_ref()
            .filter(|work| part.matches_position(&work.position))
        else {
            if received {
                model.record_ignored_reply(now, run_id, attempt, IgnoredReplyReason::StepChanged);
            }
            return Ok(false);
        };
        let Some(row) = model.get_run_request(run_id, attempt.request_id) else {
            return Ok(false);
        };
        if !matches!(row.state, RequestState::AwaitingReply { attempt: expected } if expected == attempt.attempt)
        {
            if received {
                model.record_ignored_reply(
                    now,
                    run_id,
                    attempt,
                    IgnoredReplyReason::AttemptChanged,
                );
            }
            return Ok(false);
        }
        let allow_retry =
            !stop_requested && !matches!(work.execution, WorkExecution::FinishingWithError { .. });
        model
            .update_run(
                now,
                card.checkpoint().expect("Active run has work"),
                |update| {
                    let result = match failure {
                        None => ActionAttemptResult {
                            sent: true,
                            outcome: AttemptOutcome::Succeeded,
                            effect_unknown: false,
                            issue_id: None,
                            disposition: ActionDisposition::Succeeded,
                        },
                        Some(failure) => {
                            let issue_id = update.append_action_issue(
                                failure.issue,
                                env.settings.error_message_max_bytes,
                            );
                            let outcome = match failure.source {
                                FailureSource::Transport(kind) => failure_outcome(kind, issue_id),
                                FailureSource::Governance => {
                                    AttemptOutcome::GovernanceError { issue_id }
                                }
                            };
                            let disposition = if let Some(reason) = failure.skip {
                                ActionDisposition::Skipped(reason)
                            } else if let Some(retry_at) = (allow_retry && failure.retryable)
                                .then(|| retry_at(env, attempt.attempt, now))
                                .flatten()
                            {
                                ActionDisposition::Retry { retry_at }
                            } else {
                                ActionDisposition::Failed
                            };
                            ActionAttemptResult {
                                sent: failure.sent,
                                outcome,
                                effect_unknown: failure.effect_unknown,
                                issue_id: Some(issue_id),
                                disposition,
                            }
                        }
                    };
                    update.finish_action_attempt(attempt, now, result);
                    assert!(
                        update.metadata_size()
                            <= env.settings.processing_batch_metadata_max_bytes / 2,
                        "Run metadata exceeds its reserved batch budget"
                    );
                },
            )
            .map_err(|error| model_error(env, error))?;
        if cycles_shortage {
            model.record_cycles_shortage(now, wire::METHOD, Some((run_id, attempt.request_id)));
        }
        Ok(true)
    })
}

fn classify_reply(
    env: &Environment,
    part: ActionPart,
    attempt: RequestAttempt,
    kind: &RequestKind,
    result: Result<wire::Response, GovernanceFailure>,
    now: u64,
) -> Option<ActionFailure> {
    match result {
        Ok(wire::Response {
            command: Some(wire::ResponseCommand::RegisterVote {}),
        }) if part == ActionPart::Voting => None,
        Ok(wire::Response {
            command: Some(wire::ResponseCommand::RefreshVotingPower {}),
        }) if part == ActionPart::Refresh => None,
        Ok(wire::Response {
            command: Some(wire::ResponseCommand::Error(error)),
        }) => {
            let skip = classify_skip(env, kind, &error);
            Some(ActionFailure {
                source: FailureSource::Governance,
                sent: true,
                effect_unknown: false,
                retryable: matches!(
                    error.error_type,
                    wire::UNAVAILABLE | wire::LEDGER_UPDATE_ONGOING
                ),
                skip,
                issue: RunIssue {
                    time: now,
                    scope: IssueScope::Request {
                        request_id: attempt.request_id,
                        attempt: Some(attempt.attempt),
                    },
                    source_attempt: Some((attempt.request_id, attempt.attempt)),
                    reject_code: None,
                    governance_error_type: Some(error.error_type),
                    message: error.error_message,
                    truncated: false,
                },
            })
        }
        Ok(response) => {
            let received = match response.command {
                None => "no command",
                Some(wire::ResponseCommand::RegisterVote {}) => "RegisterVote",
                Some(wire::ResponseCommand::RefreshVotingPower {}) => "RefreshVotingPower",
                Some(wire::ResponseCommand::Error(_)) => unreachable!(),
            };
            Some(transport_failure(
                attempt,
                now,
                GovernanceFailure::new(
                    &env.settings,
                    FailureKind::DecodeFailed,
                    format!("Unexpected manage_neuron response: {received}"),
                ),
            ))
        }
        Err(failure) => Some(transport_failure(attempt, now, failure)),
    }
}

fn transport_failure(
    attempt: RequestAttempt,
    now: u64,
    failure: GovernanceFailure,
) -> ActionFailure {
    ActionFailure {
        source: FailureSource::Transport(failure.kind),
        sent: failure.sent,
        effect_unknown: failure.effect_unknown,
        retryable: failure.retryable,
        skip: None,
        issue: RunIssue {
            time: now,
            scope: IssueScope::Request {
                request_id: attempt.request_id,
                attempt: Some(attempt.attempt),
            },
            source_attempt: Some((attempt.request_id, attempt.attempt)),
            reject_code: failure.reject_code,
            governance_error_type: None,
            message: failure.message,
            truncated: failure.truncated,
        },
    }
}

fn classify_skip(
    env: &Environment,
    kind: &RequestKind,
    error: &wire::GovernanceError,
) -> Option<RequestSkipReason> {
    match kind {
        RequestKind::RegisterVote { .. } => match error.error_type {
            wire::NEURON_ALREADY_VOTED => Some(RequestSkipReason::AlreadyVoted),
            wire::NOT_AUTHORIZED
                if error.error_message == "Caller is not authorized to vote for neuron." =>
            {
                Some(RequestSkipReason::PermissionLost)
            }
            _ => None,
        },
        RequestKind::RefreshVotingPower { neuron_id }
            if error.error_type == wire::NOT_AUTHORIZED
                && error.error_message
                    == format!(
                "The caller ({}) is not authorized to refresh the voting power of neuron {}.",
                env.ic.get_canister(), neuron_id,
            ) =>
        {
            Some(RequestSkipReason::PermissionLost)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifecycle_tests;
