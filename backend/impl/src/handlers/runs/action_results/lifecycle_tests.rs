use super::*;
use crate::{
    model::{
        runs::{PreparedRefreshDecision, RunUpdateError},
        ContractModel,
    },
    state::CanisterState,
    test_environment::{canister, environment},
};
use common_canister_impl::components::time::Time;
use common_canister_types::{DelayedTimestampMillis, TimestampMillis, TimestampNanos};
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{RefreshDecisionEntry, RefreshDecisionFact},
        neuron_selection::{ChangeNeuronSelectionArgs, NeuronSelectionAction},
        report::{ReportRecordKey, ReportRequestOutcome},
        storage::RunOrigin,
    },
};
use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const START: u64 = 100;
const REPLY_TIME: u64 = 110;
const RETRY_DELAY: u64 = 20;
const RETRY_AT: u64 = REPLY_TIME + RETRY_DELAY;
const NEURON_ID: u64 = 42;

struct Clock(AtomicU64);

impl Time for Clock {
    fn get_current_unix_epoch_time_nanos(&self) -> TimestampNanos {
        u128::from(self.get_current_unix_epoch_time_millis()) * 1_000_000
    }

    fn get_current_unix_epoch_time_millis(&self) -> TimestampMillis {
        self.0.load(Ordering::Relaxed)
    }

    fn get_delayed_time_millis(&self, time: TimestampMillis) -> DelayedTimestampMillis {
        DelayedTimestampMillis {
            time,
            delay: time.saturating_sub(self.get_current_unix_epoch_time_millis()),
        }
    }

    fn get_delayed_time_by_delay_millis(&self, delay: TimestampMillis) -> DelayedTimestampMillis {
        DelayedTimestampMillis {
            time: self.get_current_unix_epoch_time_millis() + delay,
            delay,
        }
    }
}

struct RefreshRun {
    clock: Rc<Clock>,
    run_id: u64,
    request_id: u64,
}

impl RefreshRun {
    fn start() -> Self {
        let clock = Rc::new(Clock(AtomicU64::new(START)));
        let mut env = environment();
        env.time = clock.clone();
        env.settings.governance_retry_delays_millis = vec![RETRY_DELAY];

        let owner = canister();
        let mut model = ContractModel::open();
        model.activate(owner, START - 2, &crate::test_environment::settings_with_first_run_delay(102));
        model
            .change_neuron_selection(
                owner,
                START - 1,
                ChangeNeuronSelectionArgs {
                    neuron_id: NEURON_ID,
                    selection_version: 0,
                },
                NeuronSelectionAction::Connect,
            )
            .unwrap();
        let connect_event_id = model.neuron_connect_event(NEURON_ID).unwrap();
        let checkpoint = model
            .begin_run(START, RunOrigin::Manual, &env.settings)
            .unwrap();
        let mut request_id = 0;
        let checkpoint = model
            .update_run(START, checkpoint, |update| {
                request_id = update.counts().requests;
                let neuron = NeuronRecord {
                    found_in_neuron_page: true,
                    found_in_ballot: false,
                    first_seen_at: Some(START),
                    connect_event_id: Some(connect_event_id),
                    first_source_attempt: None,
                    discovery_source: None,
                    full: None,
                    successful_vote_request: None,
                    permission_lost_issue: None,
                    refresh_decision: Some(RefreshDecision {
                        time: START,
                        has_direct_authority: Some(true),
                        outcome: RefreshDecisionOutcome::Required { request_id },
                    }),
                };
                update.save_refresh_decisions(
                    vec![(
                        PreparedRefreshDecision {
                            neuron_id: NEURON_ID,
                            neuron,
                            request: Some(RequestRecord {
                                created_at: START,
                                kind: RequestKind::RefreshVotingPower {
                                    neuron_id: NEURON_ID,
                                },
                                state: RequestState::Prepared,
                                last_issue: None,
                                uncertain_effect: None,
                                events: Default::default(),
                            }),
                        },
                        RefreshDecisionEntry {
                            neuron_id: NEURON_ID,
                            connect_event_id,
                            neuron_source: None,
                            neuron_discovery_source: None,
                            rules_event_id: None,
                            issue_event_id: None,
                            found_in_neuron_page: true,
                            found_in_ballot: false,
                            refreshed_at_seconds: None,
                            has_direct_authority: Some(true),
                            start_reducing_after_seconds: None,
                            refresh_window_permyriad: env.settings.refresh_window_permyriad,
                            allowed_remaining: None,
                            decided_at: START,
                            outcome: RefreshDecisionFact::RefreshVotingPower {
                                request_id,
                                attempt: 1,
                            },
                        },
                    )],
                    Some(NEURON_ID),
                );
            })
            .unwrap();
        let checkpoint = model
            .update_run(START, checkpoint, |update| {
                update.finish_refresh_preparation();
            })
            .unwrap();
        model
            .update_run(START + 1, checkpoint, |update| {
                update.start_attempt(
                    RequestAttempt {
                        request_id,
                        attempt: 1,
                    },
                    START + 1,
                );
            })
            .unwrap();

        crate::init_state(CanisterState::new(env, model));
        Self {
            clock,
            run_id: checkpoint.run_id,
            request_id,
        }
    }

    fn request(&self) -> RequestRecord {
        crate::read_state(|state| {
            state
                .get_model()
                .get_run_request(self.run_id, self.request_id)
                .unwrap()
        })
    }

    fn apply_reply(
        &self,
        attempt: u64,
        time: u64,
        reply: Result<wire::Response, GovernanceFailure>,
        stop_requested: bool,
    ) -> bool {
        self.clock.0.store(time, Ordering::Relaxed);
        apply_reply(
            &crate::get_env(),
            self.run_id,
            ActionPart::Refresh,
            RequestAttempt {
                request_id: self.request_id,
                attempt,
            },
            &self.request().kind,
            reply,
            stop_requested,
        )
        .unwrap()
    }

    fn start_retry(&self) {
        crate::mutate_state(|state| {
            let model = state.get_model_mut();
            let checkpoint = model.get_active_run().unwrap().checkpoint().unwrap();
            let checkpoint = model
                .update_run(RETRY_AT, checkpoint, |update| {
                    update.promote_action_retries(RETRY_AT, 10, 10_000);
                })
                .unwrap();
            model
                .update_run(RETRY_AT, checkpoint, |update| {
                    update.start_attempt(
                        RequestAttempt {
                            request_id: self.request_id,
                            attempt: 2,
                        },
                        RETRY_AT,
                    );
                })
                .unwrap();
        });
    }

    fn close(&self, time: u64) -> RunCheckpoint {
        crate::mutate_state(|state| {
            let model = state.get_model_mut();
            let checkpoint = model.get_active_run().unwrap().checkpoint().unwrap();
            model.finish_run(time, checkpoint, None).unwrap();
            checkpoint
        })
    }

    fn report_bytes(&self) -> Vec<u8> {
        crate::read_state(|state| {
            let runs = state.get_model().get_runs();
            let card = runs.get(self.run_id).unwrap();
            let report = runs.report_summary(&card).unwrap();
            let records = [
                ReportRecordKey::Request {
                    request_id: self.request_id,
                },
                ReportRecordKey::Attempt {
                    request_id: self.request_id,
                    attempt: 1,
                },
            ]
            .map(|key| runs.report_record(self.run_id, key).unwrap());
            candid::encode_args((report, records)).unwrap()
        })
    }
}

impl Drop for RefreshRun {
    fn drop(&mut self) {
        crate::take_state();
    }
}

fn governance_error(error_type: i32) -> wire::Response {
    wire::Response {
        command: Some(wire::ResponseCommand::Error(wire::GovernanceError {
            error_type,
            error_message: "Governance refused this refresh".into(),
        })),
    }
}

fn refresh_success() -> wire::Response {
    wire::Response {
        command: Some(wire::ResponseCommand::RefreshVotingPower {}),
    }
}

#[test]
fn a_transient_governance_refusal_schedules_the_next_attempt() {
    let run = RefreshRun::start();
    assert!(run.apply_reply(
        1,
        REPLY_TIME,
        Ok(governance_error(wire::UNAVAILABLE)),
        false
    ));

    assert!(matches!(
        run.request().state,
        RequestState::WaitingRetry {
            next_attempt: 2,
            retry_at: RETRY_AT,
        }
    ));
    assert!(run.request().uncertain_effect.is_none());
    crate::read_state(|state| {
        let model = state.get_model();
        assert_eq!(
            model.get_action_retry(run.run_id),
            Some((RETRY_AT, run.request_id, 2))
        );
        assert!(model.get_ready_action(run.run_id).is_none());
    });
}

#[test]
fn a_terminal_governance_refusal_does_not_schedule_a_retry() {
    let run = RefreshRun::start();
    assert!(run.apply_reply(
        1,
        REPLY_TIME,
        Ok(governance_error(wire::NOT_AUTHORIZED)),
        false,
    ));

    assert!(matches!(
        run.request().state,
        RequestState::Finished {
            outcome: RequestOutcome::Failed { .. },
            ..
        }
    ));
    crate::read_state(|state| {
        assert!(state.get_model().get_action_retry(run.run_id).is_none());
    });
}

#[test]
fn exhausted_retry_delays_make_a_second_transient_failure_terminal() {
    let run = RefreshRun::start();
    assert!(run.apply_reply(
        1,
        REPLY_TIME,
        Ok(governance_error(wire::UNAVAILABLE)),
        false
    ));
    run.start_retry();

    assert!(run.apply_reply(
        2,
        RETRY_AT + 1,
        Ok(governance_error(wire::UNAVAILABLE)),
        false
    ));
    assert!(matches!(
        run.request().report(run.request_id).outcome,
        ReportRequestOutcome::Failed { .. }
    ));
    crate::read_state(|state| {
        assert!(state.get_model().get_action_retry(run.run_id).is_none());
    });
}

#[test]
fn stopping_a_run_disables_retries_even_for_transient_failures() {
    let run = RefreshRun::start();
    assert!(run.apply_reply(1, REPLY_TIME, Ok(governance_error(wire::UNAVAILABLE)), true));

    assert!(matches!(
        run.request().report(run.request_id).outcome,
        ReportRequestOutcome::Failed { .. }
    ));
    crate::read_state(|state| {
        assert!(state.get_model().get_action_retry(run.run_id).is_none());
    });
}

#[test]
fn a_clean_refusal_on_retry_preserves_the_original_unknown_effect() {
    let run = RefreshRun::start();
    let mut lost_reply = GovernanceFailure::new(
        &crate::get_env().settings,
        FailureKind::Unknown,
        "Response was lost".into(),
    );
    lost_reply.retryable = true;
    assert!(run.apply_reply(1, REPLY_TIME, Err(lost_reply), false));
    let original_issue = run.request().uncertain_effect.unwrap();
    assert!(matches!(
        run.request().state,
        RequestState::WaitingRetry {
            next_attempt: 2,
            ..
        }
    ));

    run.start_retry();
    assert!(run.apply_reply(
        2,
        RETRY_AT + 1,
        Ok(governance_error(wire::NOT_AUTHORIZED)),
        false,
    ));
    let request = run.request();
    assert_ne!(request.last_issue.unwrap(), original_issue);
    assert_eq!(request.uncertain_effect, Some(original_issue));
    assert!(matches!(
        request.report(run.request_id).outcome,
        ReportRequestOutcome::Unknown { issue_id: Some(issue) } if issue == original_issue
    ));
}

#[test]
fn a_reply_from_an_old_attempt_does_not_complete_the_current_attempt() {
    let run = RefreshRun::start();
    assert!(run.apply_reply(
        1,
        REPLY_TIME,
        Ok(governance_error(wire::UNAVAILABLE)),
        false
    ));
    run.start_retry();
    let checkpoint =
        crate::read_state(|state| state.get_model().get_active_run().unwrap().checkpoint());

    assert!(!run.apply_reply(1, RETRY_AT + 1, Ok(refresh_success()), false));
    assert!(matches!(
        run.request().state,
        RequestState::AwaitingReply { attempt: 2 }
    ));
    crate::read_state(|state| {
        let model = state.get_model();
        assert_eq!(model.get_active_run().unwrap().checkpoint(), checkpoint);
        assert!(matches!(
            model.get_events(0, 1)[0].event,
            StorageEvent::ReplyIgnored {
                reason: IgnoredReplyReason::AttemptChanged,
                run_id,
                request_id,
                attempt: 1,
                ..
            } if run_id == run.run_id && request_id == run.request_id
        ));
    });
}

#[test]
fn a_late_success_after_close_only_adds_an_ignored_reply_event() {
    let run = RefreshRun::start();
    run.close(REPLY_TIME);
    let before = run.report_bytes();
    let event_count = crate::read_state(|state| state.get_model().events_len());

    assert!(!run.apply_reply(1, REPLY_TIME + 1, Ok(refresh_success()), false));
    assert_eq!(run.report_bytes(), before);
    crate::read_state(|state| {
        let model = state.get_model();
        assert!(model.get_active_run().is_none());
        assert_eq!(model.events_len(), event_count + 1);
        assert!(matches!(
            model.get_events(0, 1)[0].event,
            StorageEvent::ReplyIgnored {
                reason: IgnoredReplyReason::RunClosed,
                run_id,
                request_id,
                attempt: 1,
                attempt_event_id: Some(_),
            } if run_id == run.run_id && request_id == run.request_id
        ));
    });
}

#[test]
fn repeating_close_leaves_the_report_history_and_events_unchanged() {
    let run = RefreshRun::start();
    let checkpoint = run.close(REPLY_TIME);
    let before = run.report_bytes();
    let facts = || {
        crate::read_state(|state| {
            let model = state.get_model();
            let stats = model.get_runs().run_statistics();
            (
                model.events_len(),
                stats.completed,
                stats.partial,
                stats.failed,
            )
        })
    };
    let counts = facts();

    crate::mutate_state(|state| {
        assert!(matches!(
            state
                .get_model_mut()
                .finish_run(REPLY_TIME + 1, checkpoint, None),
            Err(RunUpdateError::StaleCheckpoint)
        ));
    });
    assert_eq!(facts(), counts);
    assert_eq!(run.report_bytes(), before);
}
