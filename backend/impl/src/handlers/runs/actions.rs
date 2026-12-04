use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use common_canister_impl::components::timer::Timer;
use contract_canister_api::types::storage::{FallbackVote, ProcessingError};
use futures::{
    channel::oneshot,
    future::{select, AbortHandle, Either, LocalBoxFuture},
    stream::FuturesUnordered,
    FutureExt, StreamExt,
};
use ic_cdk_timers::TimerId;

use crate::{
    components::{
        governance::{actions as wire, proposals},
        Environment,
    },
    model::run_data::*,
    mutate_state, read_state,
};

use super::{
    action_results,
    batch::BatchBudget,
    processor::ProcessingResult,
    requests::{execute_run_call, model_error},
};

enum Completion {
    Applied,
    Deferred,
    Stale,
}
enum Start {
    Send {
        attempt: RequestAttempt,
        kind: RequestKind,
    },
    Handled,
    Deferred,
    Stale,
}
type Pending<'a> = FuturesUnordered<LocalBoxFuture<'a, Result<Completion, ProcessingError>>>;

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
    part: ActionPart,
    abort_handle: &AbortHandle,
) -> Result<ProcessingResult, ProcessingError> {
    let card =
        active_card(checkpoint.run_id, part).filter(|card| card.checkpoint() == Some(checkpoint));
    let Some(card) = card else {
        return Ok(ProcessingResult::Stale);
    };
    if card.part(part).in_flight != 0 {
        return Err(model_error(env, "Action replies have no live owner"));
    }
    if !card.part(part).preparation_complete {
        return Err(model_error(env, "Action preparation is incomplete"));
    }
    let limit = env.settings.action_concurrency;
    let poll_records = limit.checked_mul(env.settings.action_poll_max_records);
    let poll_bytes = limit.checked_mul(env.settings.action_poll_max_bytes);
    if limit == 0
        || !poll_records
            .zip(poll_bytes)
            .is_some_and(|(records, bytes)| {
                BatchBudget::action_poll(&env.settings).take(records, bytes)
            })
    {
        return Err(model_error(
            env,
            "Action concurrency exceeds the local batch budget",
        ));
    }

    let stop = Rc::new(Cell::new(false));
    let mut pending = Pending::new();
    let mut error = None;
    let mut stale = false;
    let mut budget = BatchBudget::action_poll(&env.settings);
    loop {
        if active_card(checkpoint.run_id, part).is_none() {
            stale = true;
            stop.set(true);
        }
        if !stop.get() {
            let now = env.time.get_current_unix_epoch_time_millis();
            let retry = read_state(|state| state.get_model().get_action_retry(checkpoint.run_id));
            if retry.is_some_and(|(at, _, _)| at <= now) {
                let promoted = mutate_state(|state| {
                    let model = state.get_model_mut();
                    let Some(card) = model
                        .get_active_run()
                        .filter(|card| card.identity.id == checkpoint.run_id)
                    else {
                        return Ok(());
                    };
                    model
                        .update_run(
                            now,
                            card.checkpoint().expect("Active run has work"),
                            |update| {
                                update.promote_action_retries(
                                    now,
                                    env.settings.processing_batch_max_records,
                                    env.settings.processing_batch_max_bytes
                                        - env.settings.processing_batch_metadata_max_bytes,
                                );
                            },
                        )
                        .map(|_| ())
                        .map_err(|cause| model_error(env, cause))
                });
                if let Err(cause) = promoted {
                    stop.set(true);
                    error = Some(cause);
                }
                if !stop.get() {
                    if let Err(cause) = yield_processing(env, abort_handle).await {
                        stop.set(true);
                        error = Some(cause);
                    }
                    budget = BatchBudget::action_poll(&env.settings);
                    if !stop.get() {
                        continue;
                    }
                }
            }
            while !stop.get()
                && pending.len() < limit
                && read_state(|state| state.get_model().get_ready_action(checkpoint.run_id))
                    .is_some()
            {
                // Selection and transmission happen on first poll, using the current card revision.
                pending.push(
                    execute_next(env, checkpoint.run_id, part, Rc::clone(&stop)).boxed_local(),
                );
            }
        }
        if let Some(cause) = &error {
            show_finishing(env, checkpoint.run_id, part, cause);
        }
        if pending.is_empty() {
            if stale {
                return Ok(ProcessingResult::Stale);
            }
            if let Some(cause) = error {
                return Err(cause);
            }
            return schedule_or_finish(env, checkpoint.run_id, part);
        }

        // A poll may start several pending calls before yielding one completed result.
        if !budget.take(
            pending.len() * env.settings.action_poll_max_records,
            pending.len() * env.settings.action_poll_max_bytes,
        ) {
            if let Err(cause) = yield_processing(env, abort_handle).await {
                stop.set(true);
                error.get_or_insert(cause);
            }
            budget = BatchBudget::action_poll(&env.settings);
            continue;
        }
        let next_retry = if !stop.get() && pending.len() < limit {
            read_state(|state| state.get_model().get_action_retry(checkpoint.run_id))
                .map(|(at, _, _)| at)
        } else {
            None
        };
        let completion =
            match wait_for_completion(env, &mut pending, next_retry, abort_handle).await {
                Ok(Some(completion)) => completion,
                Ok(None) => continue,
                Err(cause) => {
                    stop.set(true);
                    error.get_or_insert(cause);
                    continue;
                }
            };
        match completion {
            Ok(Completion::Applied | Completion::Deferred) => {}
            Ok(Completion::Stale) => {
                stale = true;
                stop.set(true);
            }
            Err(cause) => {
                stop.set(true);
                error.get_or_insert(cause);
            }
        }
        // Errors are returned only after draining this pool. Dropping it would lose replies.
    }
}

fn active_card(run_id: u64, part: ActionPart) -> Option<RunCard> {
    read_state(|state| state.get_model().get_active_run()).filter(|card| {
        card.identity.id == run_id
            && card
                .work
                .as_ref()
                .is_some_and(|work| part.matches_position(&work.position))
    })
}

async fn execute_next(
    env: &Environment,
    run_id: u64,
    part: ActionPart,
    stop: Rc<Cell<bool>>,
) -> Result<Completion, ProcessingError> {
    if stop.get() {
        return Ok(Completion::Applied);
    }
    let (attempt, kind) = match start_next(env, run_id, part)? {
        Start::Send { attempt, kind } => (attempt, kind),
        Start::Handled => return Ok(Completion::Applied),
        Start::Deferred => return Ok(Completion::Deferred),
        Start::Stale => return Ok(Completion::Stale),
    };
    let args = match &kind {
        RequestKind::RegisterVote {
            neuron_id,
            proposal_id,
            vote,
            ..
        } => wire::encode_request(
            &env.settings,
            *neuron_id,
            wire::Command::RegisterVote(wire::RegisterVote {
                proposal: Some(wire::Id { id: *proposal_id }),
                vote: match vote {
                    FallbackVote::Yes => proposals::VOTE_YES,
                    FallbackVote::No => proposals::VOTE_NO,
                },
            }),
        ),
        RequestKind::RefreshVotingPower { neuron_id } => wire::encode_request(
            &env.settings,
            *neuron_id,
            wire::Command::RefreshVotingPower {},
        ),
        _ => unreachable!(),
    };
    // No await separates start_attempt from the first poll that enqueues the external call.
    let result = match args {
        Ok(args) => execute_run_call::<wire::Response>(env, wire::METHOD, &args).await,
        Err(failure) => Err(failure),
    };
    let applied =
        action_results::apply_reply(env, run_id, part, attempt, &kind, result, stop.get())?;
    // An obsolete attempt is ignored without cancelling the other requests of a live run.
    Ok(if applied || active_card(run_id, part).is_some() {
        Completion::Applied
    } else {
        Completion::Stale
    })
}

fn start_next(env: &Environment, run_id: u64, part: ActionPart) -> Result<Start, ProcessingError> {
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.identity.id == run_id)
        else {
            return Ok(Start::Stale);
        };
        let work = card.work.as_ref().expect("Active run has work");
        if !part.matches_position(&work.position) {
            return Ok(Start::Stale);
        }
        if matches!(work.execution, WorkExecution::FinishingWithError { .. }) {
            return Ok(Start::Handled);
        }
        if model
            .get_action_retry(run_id)
            .is_some_and(|(at, _, _)| at <= now)
        {
            return Ok(Start::Deferred);
        }
        let Some((_, request_id)) = model.get_ready_action(run_id) else {
            return Ok(Start::Handled);
        };
        let row = model
            .get_run_request(run_id, request_id)
            .ok_or_else(|| model_error(env, "Missing ready request"))?;
        let Some((request_part, neuron_id)) = row.kind.action() else {
            return Err(model_error(env, "Ready request is not an action"));
        };
        if request_part != part {
            return Err(model_error(env, "Ready action belongs to another run step"));
        }
        let attempt = RequestAttempt {
            request_id,
            attempt: match row.state {
                RequestState::Prepared => 1,
                RequestState::WaitingRetry {
                    next_attempt,
                    retry_at,
                } if retry_at <= now => next_attempt,
                _ => return Err(model_error(env, "Ready action is not ready")),
            },
        };
        let neuron = model
            .get_run_neuron(run_id, neuron_id)
            .ok_or_else(|| model_error(env, "Missing action neuron"))?;
        let deadline_passed = row.kind.vote_deadline_passed(now);
        let handled = neuron.permission_lost_issue.is_some() || deadline_passed;
        model
            .update_run(
                now,
                card.checkpoint().expect("Active run has work"),
                |update| {
                    if let Some(issue_id) = neuron.permission_lost_issue {
                        update.finish_unsent_action(
                            attempt,
                            now,
                            RequestOutcome::Skipped {
                                reason: RequestSkipReason::PermissionLost,
                            },
                            issue_id,
                        );
                    } else if deadline_passed {
                        let issue_id = update.append_action_issue(
                            RunIssue {
                                time: now,
                                scope: IssueScope::Request {
                                    request_id,
                                    attempt: Some(attempt.attempt),
                                },
                                source_attempt: Some((request_id, attempt.attempt)),
                                reject_code: None,
                                governance_error_type: None,
                                message: "Fallback vote was not submitted before its deadline"
                                    .into(),
                                truncated: false,
                            },
                            env.settings.error_message_max_bytes,
                        );
                        update.finish_unsent_action(
                            attempt,
                            now,
                            RequestOutcome::Failed { issue_id },
                            issue_id,
                        );
                    } else {
                        update.start_attempt(attempt, now);
                        update.set_execution(WorkExecution::Running);
                    }
                },
            )
            .map_err(|cause| model_error(env, cause))?;
        Ok(if handled {
            Start::Handled
        } else {
            Start::Send {
                attempt,
                kind: row.kind,
            }
        })
    })
}

fn schedule_or_finish(
    env: &Environment,
    run_id: u64,
    part: ActionPart,
) -> Result<ProcessingResult, ProcessingError> {
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.identity.id == run_id)
        else {
            return Ok(ProcessingResult::Stale);
        };
        let checkpoint = card.checkpoint().expect("Active run has work");
        if let Some((retry_at, request_id, next_attempt)) = model.get_action_retry(run_id) {
            let issue = model
                .get_run_request(run_id, request_id)
                .and_then(|row| row.last_issue)
                .and_then(|id| model.get_run_issue(run_id, id))
                .ok_or_else(|| model_error(env, "Retry has no saved error"))?;
            model
                .update_run(now, checkpoint, |update| {
                    update.set_execution(WorkExecution::WaitingRetry {
                        request_id,
                        next_attempt,
                        error: ProcessingError {
                            time: issue.time,
                            message: issue.message,
                        },
                    });
                    update.set_wake_at(retry_at);
                })
                .map_err(|cause| model_error(env, cause))?;
            return Ok(ProcessingResult::Schedule {
                scheduled_time: retry_at,
            });
        }
        if model.get_ready_action(run_id).is_some() {
            return Ok(ProcessingResult::Continue);
        }
        if card.part(part).in_flight != 0 || card.part(part).processed != card.part(part).required {
            return Err(model_error(env, "Action execution has unresolved requests"));
        }
        model
            .update_run(now, checkpoint, |update| {
                update.finish_action_phase(part, env.settings.neurons_page_size);
            })
            .map_err(|cause| model_error(env, cause))?;
        Ok(ProcessingResult::Continue)
    })
}

fn show_finishing(env: &Environment, run_id: u64, part: ActionPart, error: &ProcessingError) {
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.identity.id == run_id)
        else {
            return;
        };
        let pending_requests = card.part(part).in_flight;
        if card.work.as_ref().is_some_and(|work| matches!(work.execution,
            WorkExecution::FinishingWithError { pending_requests: previous, .. } if previous == pending_requests)) { return; }
        model
            .update_run(
                now,
                card.checkpoint().expect("Active run has work"),
                |update| {
                    update.set_execution(WorkExecution::FinishingWithError {
                        pending_requests,
                        error: error.clone(),
                    });
                },
            )
            .expect("Unable to persist action shutdown");
    });
}

struct WakeTimer<'a> {
    timer: &'a dyn Timer,
    id: TimerId,
    armed: Rc<Cell<bool>>,
}

impl Drop for WakeTimer<'_> {
    fn drop(&mut self) {
        // Clearing a losing wakeup must not cancel the handler.
        self.armed.set(false);
        self.timer.clear_timer(self.id);
    }
}

struct WakeGuard {
    armed: Rc<Cell<bool>>,
    abort_handle: AbortHandle,
    sender: RefCell<Option<oneshot::Sender<()>>>,
}

impl WakeGuard {
    fn fire(&self) {
        // A trapped timer message rolls this disarm back with its wakeup.
        self.armed.set(false);
        if let Some(sender) = self.sender.borrow_mut().take() {
            let _ = sender.send(());
        }
    }
}

impl Drop for WakeGuard {
    fn drop(&mut self) {
        // Cancel before the sender's destructor can wake the handler again.
        if self.armed.replace(false) {
            self.abort_handle.abort();
        }
    }
}

fn wake_at<'a>(
    env: &'a Environment,
    at: u64,
    abort_handle: &AbortHandle,
) -> Result<(WakeTimer<'a>, oneshot::Receiver<()>), ProcessingError> {
    let (sender, receiver) = oneshot::channel();
    let armed = Rc::new(Cell::new(true));
    let guard = WakeGuard {
        armed: Rc::clone(&armed),
        abort_handle: abort_handle.clone(),
        sender: RefCell::new(Some(sender)),
    };
    let delay = Duration::from_millis(env.time.get_delayed_time_millis(at).delay);
    let id = env
        .timer
        .set_timer(delay, Box::new(move || guard.fire()))
        .ok_or_else(|| model_error(env, "Unable to schedule the action wakeup"))?;
    Ok((
        WakeTimer {
            timer: env.timer.as_ref(),
            id,
            armed,
        },
        receiver,
    ))
}

async fn yield_processing(
    env: &Environment,
    abort_handle: &AbortHandle,
) -> Result<(), ProcessingError> {
    let at = env
        .time
        .get_current_unix_epoch_time_millis()
        .checked_add(env.settings.processing_step_delay_millis)
        .ok_or_else(|| model_error(env, "Processing timestamp overflow"))?;
    let (_timer, receiver) = wake_at(env, at, abort_handle)?;
    receiver
        .await
        .map_err(|_| model_error(env, "Action wakeup was interrupted"))
}

async fn wait_for_completion(
    env: &Environment,
    pending: &mut Pending<'_>,
    retry_at: Option<u64>,
    abort_handle: &AbortHandle,
) -> Result<Option<Result<Completion, ProcessingError>>, ProcessingError> {
    let Some(at) = retry_at else {
        return Ok(pending.next().await);
    };
    let (_timer, receiver) = wake_at(env, at, abort_handle)?;
    match select(pending.next(), receiver).await {
        Either::Left((completion, _)) => Ok(completion),
        Either::Right((result, _)) => result
            .map(|_| None)
            .map_err(|_| model_error(env, "Retry wakeup was interrupted")),
    }
}
