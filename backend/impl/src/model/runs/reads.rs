use common_canister_impl::stable_structures::CBor;
use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{EventId, ReadRequestParameters, RequestOrigin, RetryScheduled},
        storage::ProcessingError,
    },
};

use super::{events::RequiredFactKind, increment, RunUpdate};
use crate::model::run_data::*;

impl RunUpdate<'_> {
    pub fn prepare_read(
        &mut self,
        time: TimestampMillis,
        parameters: ReadRequestParameters,
    ) -> RequestAttempt {
        let run_id = self.card.identity.id;
        let request_id = self.card.counts.requests;
        let kind = RequestKind::from_read_parameters(&parameters);
        if matches!(parameters, ReadRequestParameters::VotingPowerRules) {
            self.card.voting_power_rules = VotingPowerRules::Loading;
        }
        assert!(
            !self.records.requests.contains_key(&(run_id, request_id)),
            "Read request already exists"
        );
        assert!(
            !self
                .records
                .attempts
                .contains_key(&(run_id, (request_id, 1))),
            "Read attempt already exists"
        );
        let obligation = self
            .journal
            .require(RequiredFactKind::RequestPrepared { request_id });
        let event_id = self.journal.record(
            obligation,
            StorageEvent::RequestPrepared {
                run_id,
                request_id,
                method: parameters.method().to_owned(),
                parameters: parameters.clone(),
                attempt: 1,
                prepared_at: time,
            },
        );
        self.records.requests.insert(
            (run_id, request_id),
            CBor(RequestRecord {
                created_at: time,
                kind,
                state: RequestState::Prepared,
                last_issue: None,
                uncertain_effect: None,
                events: RequestEventRefs {
                    origin: Some(RequestOrigin::ReadRequest { event_id }),
                    read_preparation: Some(ReadPreparation {
                        run_id,
                        request_id,
                        event_id,
                        parameters,
                    }),
                    ..Default::default()
                },
            }),
        );
        self.records.attempts.insert(
            (run_id, (request_id, 1)),
            CBor(AttemptRecord::Prepared { prepared_at: time }),
        );
        increment(&mut self.card.counts.requests);
        increment(&mut self.card.counts.attempts);
        RequestAttempt {
            request_id,
            attempt: 1,
        }
    }

    fn require_read_preparation<'a>(
        &self,
        request_id: u64,
        row: &'a RequestRecord,
    ) -> &'a ReadPreparation {
        row.read_preparation(self.card.identity.id, request_id)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    pub(super) fn successful_read_event(
        &self,
        request: RequestAttempt,
        row: &RequestRecord,
    ) -> Option<EventId> {
        self.require_read_preparation(request.request_id, row);
        let event_id = row
            .events
            .attempt_event_id(request.attempt, AttemptEventKind::Finished)?;
        let key = (self.card.identity.id, (request.request_id, request.attempt));
        self.records
            .attempts
            .get(&key)
            .filter(|attempt| {
                matches!(
                    &attempt.0,
                    AttemptRecord::Finished {
                        outcome: AttemptOutcome::Succeeded,
                        ..
                    }
                )
            })
            .map(|_| event_id)
    }

    pub fn set_execution(&mut self, execution: WorkExecution) {
        let work = self.card.work.as_mut().expect("Active run has no work");
        let changed = work.execution.event_mode() != execution.event_mode();
        work.execution = execution;
        if changed {
            let obligation = self.journal.require(RequiredFactKind::StateChanged);
            self.record_state_change(obligation);
        }
    }

    pub fn start_read_attempt(
        &mut self,
        request: RequestAttempt,
        time: TimestampMillis,
        method: &str,
    ) {
        let run_id = self.card.identity.id;
        let key = (run_id, request.request_id);
        let mut row = self
            .records
            .requests
            .get(&key)
            .expect("Missing read request")
            .0;
        let prepared = self.require_read_preparation(request.request_id, &row);
        let origin = RequestOrigin::ReadRequest {
            event_id: prepared.event_id,
        };
        assert_eq!(
            method,
            prepared.parameters.method(),
            "Read method changed after preparation"
        );
        assert!(
            matches!(&row.state, RequestState::Prepared) && request.attempt == 1
                || matches!(&row.state, RequestState::WaitingRetry {next_attempt, retry_at}
                if *next_attempt == request.attempt && time >= *retry_at),
            "Read attempt is not ready"
        );
        let previous_attempt_event_id = if request.attempt == 1 {
            assert!(
                row.events.last_attempt.is_none(),
                "First read attempt already started"
            );
            None
        } else {
            let previous = request
                .attempt
                .checked_sub(1)
                .expect("Invalid attempt number");
            Some(
                row.events
                    .attempt_event_id(previous, AttemptEventKind::Finished)
                    .expect("Read retry does not address its previous outcome"),
            )
        };
        let attempt_key = (run_id, (request.request_id, request.attempt));
        let prepared_at = match self
            .records
            .attempts
            .get(&attempt_key)
            .expect("Missing read attempt")
            .0
        {
            AttemptRecord::Prepared { prepared_at } => prepared_at,
            _ => panic!("Read attempt already started"),
        };
        let obligation = self.journal.require(RequiredFactKind::AttemptStarted {
            request_id: request.request_id,
            attempt: request.attempt,
        });
        let started = self.journal.record(
            obligation,
            StorageEvent::AttemptStarted {
                run_id,
                request_id: request.request_id,
                attempt: request.attempt,
                request_origin: origin,
                previous_attempt_event_id,
            },
        );
        self.records.attempts.insert(
            attempt_key,
            CBor(AttemptRecord::AwaitingReply {
                prepared_at,
                sent_at: time,
            }),
        );
        row.state = RequestState::AwaitingReply {
            attempt: request.attempt,
        };
        row.events.last_attempt = Some(AttemptEventRef {
            id: started,
            attempt: request.attempt,
            kind: AttemptEventKind::Started,
        });
        self.records.requests.insert(key, CBor(row));
        self.set_execution(WorkExecution::Running);
    }

    pub fn finish_read_attempt(
        &mut self,
        request: RequestAttempt,
        time: TimestampMillis,
        failure: Option<ReadAttemptFailure>,
        max_message_bytes: usize,
    ) -> Option<u64> {
        let run_id = self.card.identity.id;
        let key = (run_id, request.request_id);
        let mut row = self
            .records
            .requests
            .get(&key)
            .expect("Missing read request")
            .0;
        self.require_read_preparation(request.request_id, &row);
        assert!(
            matches!(row.state, RequestState::AwaitingReply {attempt} if attempt == request.attempt),
            "Read result does not belong to the current attempt"
        );
        let started = row
            .events
            .attempt_event_id(request.attempt, AttemptEventKind::Started)
            .expect("Read result does not address its start");
        let attempt_key = (run_id, (request.request_id, request.attempt));
        let (prepared_at, started_at) = match self
            .records
            .attempts
            .get(&attempt_key)
            .expect("Missing read attempt")
            .0
        {
            AttemptRecord::AwaitingReply {
                prepared_at,
                sent_at,
            } => (prepared_at, sent_at),
            _ => panic!("Read attempt already finished"),
        };
        let mut retry = None;
        let mut error = None;
        let (sent, outcome, state) = if let Some(mut failure) = failure {
            assert!(
                matches!(&failure.issue.scope, IssueScope::Request {request_id, attempt: Some(attempt)}
                if *request_id == request.request_id && *attempt == request.attempt),
                "Read error belongs to another attempt"
            );
            assert_eq!(
                failure.issue.source_attempt,
                Some((request.request_id, request.attempt)),
                "Read error source belongs to another attempt"
            );
            failure.issue.limit_message(max_message_bytes);
            let issue_id = self.card.counts.issues;
            let state = if let Some(retry_at) = failure.retry_at {
                let next_attempt = request
                    .attempt
                    .checked_add(1)
                    .expect("Attempt number exhausted");
                assert!(
                    !self
                        .records
                        .attempts
                        .contains_key(&(run_id, (request.request_id, next_attempt))),
                    "Read retry already prepared"
                );
                retry = Some(RetryScheduled {
                    reason_issue_id: issue_id,
                    next_attempt,
                    prepared_at: time,
                    delay_millis: retry_at
                        .checked_sub(time)
                        .expect("Read retry precedes its result"),
                    retry_at,
                });
                RequestState::WaitingRetry {
                    next_attempt,
                    retry_at,
                }
            } else {
                RequestState::Finished {
                    finished_at: time,
                    outcome: if matches!(failure.kind, RequestFailureKind::Unknown) {
                        RequestOutcome::Unknown { issue_id }
                    } else {
                        RequestOutcome::Failed { issue_id }
                    },
                }
            };
            row.last_issue = Some(issue_id);
            error = Some((issue_id, failure.issue));
            (failure.sent, failure.kind.attempt_outcome(issue_id), state)
        } else {
            (
                true,
                AttemptOutcome::Succeeded,
                RequestState::Finished {
                    finished_at: time,
                    outcome: RequestOutcome::Succeeded,
                },
            )
        };
        let attempt = AttemptRecord::Finished {
            prepared_at,
            sent_at: sent.then_some(started_at),
            finished_at: time,
            outcome,
            effect_unknown: false,
        };
        row.state = state;
        // A read has no external mutation to carry forward; success after Unknown is valid.
        row.uncertain_effect = None;
        row.events.uncertain_effect_event_id = None;
        let obligation = self.journal.require(RequiredFactKind::AttemptFinished {
            request_id: request.request_id,
            attempt: request.attempt,
        });
        let finished = self.journal.record(
            obligation,
            StorageEvent::AttemptFinished {
                run_id,
                request_id: request.request_id,
                attempt: request.attempt,
                started_event_id: started,
                sent,
                effect_unknown: false,
                outcome: attempt
                    .clone()
                    .report(request.request_id, request.attempt, false)
                    .outcome,
                request_outcome: row.clone().report(request.request_id).outcome,
                error: error.as_ref().map(|(id, issue)| issue.clone().report(*id)),
                retry: retry.clone(),
            },
        );
        let issue_id = error.as_ref().map(|(id, _)| *id);
        if let Some((id, issue)) = error {
            self.records.issues.insert(
                (run_id, id),
                CBor(StoredIssue {
                    data: issue,
                    event_id: Some(finished),
                }),
            );
            increment(&mut self.card.counts.issues);
        }
        row.events.last_attempt = Some(AttemptEventRef {
            id: finished,
            attempt: request.attempt,
            kind: AttemptEventKind::Finished,
        });
        self.records.attempts.insert(attempt_key, CBor(attempt));
        self.records.requests.insert(key, CBor(row));
        if let Some(retry) = retry {
            self.records.attempts.insert(
                (run_id, (request.request_id, retry.next_attempt)),
                CBor(AttemptRecord::Prepared {
                    prepared_at: retry.prepared_at,
                }),
            );
            increment(&mut self.card.counts.attempts);
            let issue = self
                .records
                .issues
                .get(&(run_id, retry.reason_issue_id))
                .expect("Missing read retry error");
            let message = issue.message.clone();
            self.card
                .work
                .as_mut()
                .expect("Active run has no work")
                .wake_at = retry.retry_at;
            self.set_execution(WorkExecution::WaitingRetry {
                request_id: request.request_id,
                next_attempt: retry.next_attempt,
                error: ProcessingError { time, message },
            });
        }
        issue_id
    }

    pub fn append_run_issue(&mut self, mut issue: RunIssue, max_message_bytes: usize) -> u64 {
        let run_id = self.card.identity.id;
        let issue_id = self.card.counts.issues;
        let source_event_id = issue.source_attempt.map(|(request_id, attempt)| {
            let row = self
                .records
                .requests
                .get(&(run_id, request_id))
                .expect("Issue source request is missing")
                .0;
            self.successful_read_event(
                RequestAttempt {
                    request_id,
                    attempt,
                },
                &row,
            )
            .expect("Data issue does not address its successful read")
        });
        issue.limit_message(max_message_bytes);
        let obligation = self
            .journal
            .require(RequiredFactKind::IssueRecorded { issue_id });
        let event_id = self.journal.record(
            obligation,
            StorageEvent::RunIssueRecorded {
                run_id,
                issue: issue.clone().report(issue_id),
                source_event_id,
            },
        );
        self.records.issues.insert(
            (run_id, issue_id),
            CBor(StoredIssue {
                data: issue,
                event_id: Some(event_id),
            }),
        );
        increment(&mut self.card.counts.issues);
        issue_id
    }
}
