use candid::CandidType;
use contract_canister_api::types::events::ReadRequestParameters;
use contract_canister_api::types::storage::ProcessingError;
use serde::de::DeserializeOwned;

use crate::{
    components::{
        governance::{
            self,
            call::{self, FailureKind, GovernanceFailure},
        },
        Environment,
    },
    model::run_data::*,
    mutate_state, read_state,
};

pub enum ReadOutcome<T> {
    Succeeded {
        checkpoint: RunCheckpoint,
        value: T,
    },
    Retry {
        checkpoint: RunCheckpoint,
        request: RequestAttempt,
        retry_at: u64,
    },
    Failed {
        checkpoint: RunCheckpoint,
        issue_id: u64,
        failure: GovernanceFailure,
    },
    Stale,
}

pub fn model_error(env: &Environment, error: impl std::fmt::Debug) -> ProcessingError {
    ProcessingError {
        time: env.time.get_current_unix_epoch_time_millis(),
        message: format!("Run state update failed: {error:?}"),
    }
}

pub fn retry_at(env: &Environment, attempt: u64, now: u64) -> Option<u64> {
    let index = usize::try_from(attempt.checked_sub(1)?).ok()?;
    env.settings
        .governance_retry_delays_millis
        .get(index)
        .and_then(|delay| now.checked_add(*delay))
}

pub fn failure_outcome(kind: FailureKind, issue_id: u64) -> AttemptOutcome {
    request_failure_kind(kind).attempt_outcome(issue_id)
}

fn request_failure_kind(kind: FailureKind) -> RequestFailureKind {
    match kind {
        FailureKind::InvalidRequest => RequestFailureKind::InvalidRequest,
        FailureKind::SendFailed => RequestFailureKind::SendFailed,
        FailureKind::InsufficientCycles => RequestFailureKind::InsufficientCycles,
        FailureKind::Rejected => RequestFailureKind::Rejected,
        FailureKind::Unknown => RequestFailureKind::Unknown,
        FailureKind::DecodeFailed | FailureKind::DecodeQuotaExceeded => {
            RequestFailureKind::DecodeFailed
        }
        FailureKind::ResponseTooLarge => RequestFailureKind::ResponseTooLarge,
    }
}

pub(super) fn received_reply<T>(result: &Result<T, GovernanceFailure>) -> bool {
    result.as_ref().map_or_else(
        |failure| {
            failure.sent
                && matches!(
                    failure.kind,
                    FailureKind::Rejected
                        | FailureKind::DecodeFailed
                        | FailureKind::DecodeQuotaExceeded
                        | FailureKind::ResponseTooLarge
                )
        },
        |_| true,
    )
}

pub(super) async fn execute_run_call<T: CandidType + DeserializeOwned>(
    env: &Environment,
    method: &str,
    args: &[u8],
) -> Result<T, GovernanceFailure> {
    call::execute::<T>(&env.settings, method, args).await
}

pub async fn execute_read<T: CandidType + DeserializeOwned>(
    env: &Environment,
    checkpoint: RunCheckpoint,
    request: RequestAttempt,
) -> Result<ReadOutcome<T>, ProcessingError> {
    let parameters = read_state(|state| {
        state
            .get_model()
            .get_read_request_parameters(checkpoint.run_id, request.request_id)
    })
    .expect("Prepared read parameters are missing");
    let method = parameters.method();
    let single_proposal =
        matches!(&parameters, ReadRequestParameters::ProposalPage(page) if page.page_size == 1);
    // The immutable preparation is also the input of the real encoder, including retries.
    let args = match parameters {
        ReadRequestParameters::NeuronPage(page) => {
            governance::encode_prepared_neuron_page(&env.settings, page)
        }
        ReadRequestParameters::VotingPowerRules => {
            governance::economics::encode_request(&env.settings)
        }
        ReadRequestParameters::ProposalPage(page) => {
            governance::proposals::encode_prepared_request(&env.settings, page)
        }
    };
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        state.get_model_mut().update_run(now, checkpoint, |update| {
            update.start_read_attempt(request, now, method);
        })
    })
    .map_err(|error| model_error(env, error))?;

    // The send is polled in the same message as AwaitingReply; there is no intervening await.
    let result = match args {
        Ok(args) => execute_run_call(env, method, &args).await,
        Err(error) => Err(error),
    };
    let now = env.time.get_current_unix_epoch_time_millis();
    let received = received_reply(&result);
    mutate_state(|state| {
        use contract_canister_api::types::events::IgnoredReplyReason;
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.identity.id == checkpoint.run_id)
        else {
            if received {
                model.record_ignored_reply(
                    now,
                    checkpoint.run_id,
                    request,
                    IgnoredReplyReason::RunClosed,
                );
            }
            return Ok(ReadOutcome::Stale);
        };
        let Some(row) = model.get_run_request(checkpoint.run_id, request.request_id) else {
            return Ok(ReadOutcome::Stale);
        };
        if !matches!(row.state, RequestState::AwaitingReply { attempt } if attempt == request.attempt)
        {
            if received {
                model.record_ignored_reply(
                    now,
                    checkpoint.run_id,
                    request,
                    IgnoredReplyReason::AttemptChanged,
                );
            }
            return Ok(ReadOutcome::Stale);
        }
        let current = card.checkpoint().expect("Active run has work");
        match result {
            Ok(value) => {
                let next = model
                    .update_run(now, current, |update| {
                        update.finish_read_attempt(
                            request,
                            now,
                            None,
                            env.settings.error_message_max_bytes,
                        );
                    })
                    .map_err(|error| model_error(env, error))?;
                Ok(ReadOutcome::Succeeded {
                    checkpoint: next,
                    value,
                })
            }
            Err(failure) => {
                let retry_at = failure
                    .retryable
                    .then(|| retry_at(env, request.attempt, now))
                    .flatten();
                let message = if single_proposal
                    && governance::proposals::can_reduce_page(failure.kind)
                {
                    format!("Could not read a single proposal. Older proposals could not be checked. {}", failure.message)
                } else {
                    failure.message.clone()
                };
                let mut issue_id = 0;
                let next_request = RequestAttempt {
                    request_id: request.request_id,
                    attempt: request
                        .attempt
                        .checked_add(1)
                        .expect("Attempt number exhausted"),
                };
                let next = model
                    .update_run(now, current, |update| {
                        issue_id = update
                            .finish_read_attempt(
                                request,
                                now,
                                Some(ReadAttemptFailure {
                                    kind: request_failure_kind(failure.kind),
                                    sent: failure.sent,
                                    retry_at,
                                    issue: RunIssue {
                                        time: now,
                                        scope: IssueScope::Request {
                                            request_id: request.request_id,
                                            attempt: Some(request.attempt),
                                        },
                                        source_attempt: Some((request.request_id, request.attempt)),
                                        reject_code: failure.reject_code,
                                        governance_error_type: None,
                                        message,
                                        truncated: failure.truncated,
                                    },
                                }),
                                env.settings.error_message_max_bytes,
                            )
                            .expect("Read failure has no issue");
                    })
                    .map_err(|error| model_error(env, error))?;
                if failure.kind == FailureKind::InsufficientCycles {
                    model.record_cycles_shortage(
                        now,
                        method,
                        Some((checkpoint.run_id, request.request_id)),
                    );
                }
                Ok(match retry_at {
                    Some(retry_at) => ReadOutcome::Retry {
                        checkpoint: next,
                        request: next_request,
                        retry_at,
                    },
                    None => ReadOutcome::Failed {
                        checkpoint: next,
                        issue_id,
                        failure,
                    },
                })
            }
        }
    })
}
