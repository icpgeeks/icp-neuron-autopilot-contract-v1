use common_canister_impl::stable_structures::CBor;
use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::events::{
        EventId, PendingRunAttempt, RequestOrigin, RetryScheduled, UnsentActionReason,
    },
};
use ic_stable_structures::Storable;

use super::{increment, RequiredFactKind, RunUpdate, RunsStorage};
use crate::model::run_data::*;

impl RunsStorage {
    pub fn get_issue(&self, run_id: u64, issue_id: u64) -> Option<RunIssue> {
        self.records
            .issues
            .get(&(run_id, issue_id))
            .map(|issue| issue.0.data)
    }

    pub fn get_issue_event(
        &self,
        run_id: u64,
        issue_id: u64,
    ) -> Option<contract_canister_api::types::events::EventId> {
        self.records
            .issues
            .get(&(run_id, issue_id))
            .and_then(|issue| issue.event_id)
    }
}

impl RunUpdate<'_> {
    pub(super) fn action_origin(&self, row: &RequestRecord) -> RequestOrigin {
        let origin = row
            .events
            .origin
            .expect("Action request has no decision origin");
        assert!(
            matches!(
                (origin, &row.kind),
                (
                    RequestOrigin::VoteDecision { .. },
                    RequestKind::RegisterVote { .. }
                ) | (
                    RequestOrigin::RefreshDecision { .. },
                    RequestKind::RefreshVotingPower { .. }
                )
            ),
            "Action request does not match its decision origin"
        );
        origin
    }

    pub(super) fn previous_action_attempt(
        &self,
        attempt: RequestAttempt,
        row: &RequestRecord,
    ) -> Option<EventId> {
        if attempt.attempt == 1 {
            assert!(
                row.events.last_attempt.is_none(),
                "First action attempt already recorded"
            );
            None
        } else {
            let previous = attempt
                .attempt
                .checked_sub(1)
                .expect("Invalid attempt number");
            Some(
                row.events
                    .attempt_event_id(previous, AttemptEventKind::Finished)
                    .expect("Action retry does not match its previous outcome"),
            )
        }
    }

    fn action_error(&self, issue_id: u64) -> StoredIssue {
        self.records
            .issues
            .get(&(self.card.identity.id, issue_id))
            .expect("Action issue is missing")
            .0
    }

    fn attach_action_error(&mut self, issue_id: u64, mut issue: StoredIssue, event_id: EventId) {
        assert!(
            issue.event_id.is_none(),
            "Action error already has an event"
        );
        issue.event_id = Some(event_id);
        self.records
            .issues
            .insert((self.card.identity.id, issue_id), CBor(issue));
    }

    pub(super) fn part_mut(&mut self, part: ActionPart) -> &mut PartProgress {
        match part {
            ActionPart::Voting => &mut self.card.voting,
            ActionPart::Refresh => &mut self.card.refresh,
        }
    }

    pub fn finish_action_phase(&mut self, part: ActionPart, neurons_page_size: u64) {
        let work = self.card.work.as_mut().expect("Action phase has no work");
        assert!(
            part.matches_position(&work.position),
            "Cannot finish another action phase"
        );
        work.execution = WorkExecution::Running;
        work.position = match part {
            ActionPart::Voting => RunPosition::FindNeurons(NeuronLoadWork::new(neurons_page_size)),
            ActionPart::Refresh => RunPosition::SaveReport,
        };
        let fact = self.journal.require(RequiredFactKind::StateChanged);
        self.record_state_change(fact);
    }

    pub fn promote_action_retries(
        &mut self,
        now: TimestampMillis,
        max_records: usize,
        max_bytes: usize,
    ) {
        let run_id = self.card.identity.id;
        let mut records = 0;
        let mut bytes = 0;
        let mut requests = Vec::new();
        loop {
            let candidate = self
                .records
                .action_retries
                .range((run_id, (0, 0))..=(run_id, (now, u64::MAX)))
                .next()
                .map(|entry| (*entry.key(), entry.value()));
            let Some((retry_key, next_attempt)) = candidate else {
                break;
            };
            let request_id = retry_key.1 .1;
            let row = self
                .records
                .requests
                .get(&(run_id, request_id))
                .expect("Missing retry request");
            assert!(
                matches!(row.state, RequestState::WaitingRetry { next_attempt: expected, retry_at }
                if expected == next_attempt && retry_at == retry_key.1.0),
                "Retry index disagrees with its request"
            );
            let priority = row.kind.action_priority().expect("Retry is not an action");
            let ready_key = (run_id, priority);
            let size = retry_key.to_bytes().len()
                + next_attempt.to_bytes().len()
                + ready_key.to_bytes().len()
                + request_id.to_bytes().len();
            if records + 2 > max_records || bytes + size > max_bytes {
                break;
            }
            self.records.action_retries.remove(&retry_key);
            assert!(
                self.records
                    .ready_actions
                    .insert(ready_key, request_id)
                    .is_none(),
                "Retry is already ready"
            );
            requests.push(PendingRunAttempt {
                request_id,
                attempt: next_attempt,
                last_event_id: row.events.last_attempt_event_id(),
                request_origin: row.events.origin,
            });
            records += 2;
            bytes += size;
        }
        assert!(records > 0, "Retry promotion made no progress");
        let fact = self.journal.require(RequiredFactKind::ActionRetriesReady);
        self.journal
            .record(fact, StorageEvent::ActionRetriesReady { run_id, requests });
    }

    pub fn finish_action_attempt(
        &mut self,
        attempt: RequestAttempt,
        time: TimestampMillis,
        result: ActionAttemptResult,
    ) {
        let run_id = self.card.identity.id;
        let key = (run_id, attempt.request_id);
        let row = self
            .records
            .requests
            .get(&key)
            .expect("Missing action request")
            .0;
        let (part, neuron_id) = row.kind.action().expect("Expected an action request");
        self.action_origin(&row);
        let started_event_id = row
            .events
            .attempt_event_id(attempt.attempt, AttemptEventKind::Started)
            .expect("Action result does not match its start");
        let retry = match result.disposition {
            ActionDisposition::Retry { retry_at } => Some(RetryScheduled {
                reason_issue_id: result.issue_id.expect("Action retry needs an issue"),
                next_attempt: attempt
                    .attempt
                    .checked_add(1)
                    .expect("Attempt number exhausted"),
                prepared_at: time,
                delay_millis: retry_at
                    .checked_sub(time)
                    .expect("Retry predates its outcome"),
                retry_at,
            }),
            _ => None,
        };
        let uncertain = row.uncertain_effect.or(if result.effect_unknown {
            Some(result.issue_id.expect("An unknown effect needs an issue"))
        } else {
            None
        });
        let permission_lost = matches!(
            result.disposition,
            ActionDisposition::Skipped(RequestSkipReason::PermissionLost)
        );
        let succeeded = matches!(result.disposition, ActionDisposition::Succeeded);
        let resolves_uncertainty = succeeded
            || matches!(
                result.disposition,
                ActionDisposition::Skipped(RequestSkipReason::AlreadyVoted)
            );
        let outcome = match &result.disposition {
            ActionDisposition::Succeeded => Some(RequestOutcome::Succeeded),
            ActionDisposition::Skipped(reason) => {
                Some(if resolves_uncertainty || uncertain.is_none() {
                    RequestOutcome::Skipped {
                        reason: reason.clone(),
                    }
                } else {
                    RequestOutcome::Unknown {
                        issue_id: uncertain.unwrap(),
                    }
                })
            }
            ActionDisposition::Failed => Some(terminal_failure(
                uncertain,
                result.issue_id.expect("Missing failure issue"),
            )),
            ActionDisposition::Retry { .. } => None,
        };
        let state = if let Some(outcome) = &outcome {
            RequestState::Finished {
                finished_at: time,
                outcome: outcome.clone(),
            }
        } else if let ActionDisposition::Retry { retry_at } = &result.disposition {
            let next_attempt = attempt
                .attempt
                .checked_add(1)
                .expect("Attempt number exhausted");
            self.insert_attempt(attempt.request_id, next_attempt, time);
            RequestState::WaitingRetry {
                next_attempt,
                retry_at: *retry_at,
            }
        } else {
            unreachable!()
        };
        let fact = self.journal.require(RequiredFactKind::AttemptFinished {
            request_id: attempt.request_id,
            attempt: attempt.attempt,
        });
        self.finish_attempt(
            attempt,
            time,
            result.sent,
            result.effect_unknown,
            result.outcome,
            state,
        );
        let mut row = self
            .records
            .requests
            .get(&key)
            .expect("Missing action request")
            .0;
        row.last_issue = result.issue_id.or(row.last_issue);
        row.uncertain_effect = if resolves_uncertainty {
            None
        } else {
            uncertain
        };
        {
            let error = result.issue_id.map(|id| (id, self.action_error(id)));
            let attempt_record = self
                .records
                .attempts
                .get(&(run_id, (attempt.request_id, attempt.attempt)))
                .expect("Action outcome is missing")
                .0;
            let event_id = self.journal.record(
                fact,
                StorageEvent::AttemptFinished {
                    run_id,
                    request_id: attempt.request_id,
                    attempt: attempt.attempt,
                    started_event_id,
                    sent: result.sent,
                    effect_unknown: result.effect_unknown,
                    outcome: attempt_record
                        .report(attempt.request_id, attempt.attempt, true)
                        .outcome,
                    request_outcome: row.clone().report(attempt.request_id).outcome,
                    error: error
                        .as_ref()
                        .map(|(id, issue)| issue.data.clone().report(*id)),
                    retry,
                },
            );
            if let Some((id, issue)) = error {
                self.attach_action_error(id, issue, event_id);
            }
            row.events.last_attempt = Some(AttemptEventRef {
                id: event_id,
                attempt: attempt.attempt,
                kind: AttemptEventKind::Finished,
            });
            if resolves_uncertainty {
                row.events.uncertain_effect_event_id = None;
            } else if result.effect_unknown {
                row.events.uncertain_effect_event_id.get_or_insert(event_id);
            }
        }
        self.records.requests.insert(key, CBor(row));
        let work = self.card.work.as_mut().expect("Action has no work");
        let before = work.pending_actions.len();
        work.pending_actions.retain(|pending| {
            pending.request_id != attempt.request_id || pending.attempt != attempt.attempt
        });
        assert_eq!(
            before,
            work.pending_actions.len() + 1,
            "Action was not tracked"
        );
        let progress = self.part_mut(part);
        progress.in_flight = progress
            .in_flight
            .checked_sub(1)
            .expect("Action count underflow");
        if outcome.is_none() && uncertain.is_some() {
            increment(&mut progress.pending_uncertain);
        }
        if let Some(outcome) = &outcome {
            count_outcome(progress, outcome, result.issue_id);
        }
        if succeeded && part == ActionPart::Voting {
            let key = (run_id, neuron_id);
            let mut neuron = self
                .records
                .neurons
                .get(&key)
                .expect("Missing action neuron")
                .0;
            neuron
                .successful_vote_request
                .get_or_insert(attempt.request_id);
            self.records.neurons.insert(key, CBor(neuron));
        }
        if permission_lost {
            let key = (run_id, neuron_id);
            let mut neuron = self
                .records
                .neurons
                .get(&key)
                .expect("Missing action neuron")
                .0;
            neuron
                .permission_lost_issue
                .get_or_insert(result.issue_id.expect("Missing permission issue"));
            self.records.neurons.insert(key, CBor(neuron));
        }
    }

    pub fn finish_unsent_action(
        &mut self,
        attempt: RequestAttempt,
        time: TimestampMillis,
        outcome: RequestOutcome,
        issue_id: u64,
    ) {
        let run_id = self.card.identity.id;
        let key = (run_id, attempt.request_id);
        let mut row = self
            .records
            .requests
            .get(&key)
            .expect("Missing action request")
            .0;
        assert!(
            matches!(row.state, RequestState::Prepared)
                || matches!(row.state, RequestState::WaitingRetry { next_attempt, .. } if next_attempt == attempt.attempt),
            "Cannot cancel a sent or finished action"
        );
        let (part, _) = row.kind.action().expect("Expected an action request");
        let priority = row.kind.action_priority().expect("Missing action priority");
        let attempt_key = (run_id, (attempt.request_id, attempt.attempt));
        let prepared_at = match self
            .records
            .attempts
            .get(&attempt_key)
            .expect("Missing prepared attempt")
            .0
        {
            AttemptRecord::Prepared { prepared_at } => prepared_at,
            _ => panic!("Cannot cancel a sent attempt"),
        };
        let request_origin = self.action_origin(&row);
        let previous_attempt_event_id = self.previous_action_attempt(attempt, &row);
        let issue = self.action_error(issue_id);
        let reason = match &outcome {
            RequestOutcome::Skipped {
                reason: RequestSkipReason::PermissionLost,
            } => UnsentActionReason::PermissionLost {
                cause_event_id: issue.event_id.expect("Permission loss has no cause"),
            },
            RequestOutcome::Failed { .. } => match row.kind {
                RequestKind::RegisterVote {
                    deadline_timestamp_seconds: Some(deadline),
                    ..
                } => UnsentActionReason::DeadlinePassed {
                    deadline_timestamp_seconds: deadline,
                    checked_at: time,
                },
                _ => panic!("Cancelled action has no deadline"),
            },
            _ => panic!("Invalid unsent action disposition"),
        };
        let fact = self.journal.require(RequiredFactKind::AttemptNotSent {
            request_id: attempt.request_id,
            attempt: attempt.attempt,
        });
        self.records.attempts.insert(
            attempt_key,
            CBor(AttemptRecord::Finished {
                prepared_at,
                sent_at: None,
                finished_at: time,
                outcome: AttemptOutcome::NotSent,
                effect_unknown: false,
            }),
        );
        self.records.ready_actions.remove(&(run_id, priority));
        if let RequestState::WaitingRetry { retry_at, .. } = row.state {
            self.records
                .action_retries
                .remove(&(run_id, (retry_at, attempt.request_id)));
            if row.uncertain_effect.is_some() {
                let progress = self.part_mut(part);
                progress.pending_uncertain = progress
                    .pending_uncertain
                    .checked_sub(1)
                    .expect("Uncertain action count underflow");
            }
        }
        let outcome = match row.uncertain_effect {
            Some(issue_id) => RequestOutcome::Unknown { issue_id },
            None => outcome,
        };
        count_outcome(self.part_mut(part), &outcome, Some(issue_id));
        row.state = RequestState::Finished {
            finished_at: time,
            outcome,
        };
        row.last_issue = Some(issue_id);
        let owns_error = matches!(&reason, UnsentActionReason::DeadlinePassed { .. });
        let event_id = self.journal.record(
            fact,
            StorageEvent::AttemptNotSent {
                run_id,
                request_id: attempt.request_id,
                attempt: attempt.attempt,
                request_origin,
                previous_attempt_event_id,
                uncertain_effect_event_id: row.events.uncertain_effect_event_id,
                reason,
                request_outcome: row.clone().report(attempt.request_id).outcome,
                error: owns_error.then(|| issue.data.clone().report(issue_id)),
            },
        );
        if owns_error {
            self.attach_action_error(issue_id, issue, event_id);
        }
        row.events.last_attempt = Some(AttemptEventRef {
            id: event_id,
            attempt: attempt.attempt,
            kind: AttemptEventKind::NotSent,
        });
        self.records.requests.insert(key, CBor(row));
    }
}

fn terminal_failure(uncertain: Option<u64>, issue_id: u64) -> RequestOutcome {
    match uncertain {
        Some(issue_id) => RequestOutcome::Unknown { issue_id },
        None => RequestOutcome::Failed { issue_id },
    }
}

fn count_outcome(progress: &mut PartProgress, outcome: &RequestOutcome, issue_id: Option<u64>) {
    increment(&mut progress.processed);
    match outcome {
        RequestOutcome::Succeeded => increment(&mut progress.succeeded),
        RequestOutcome::Skipped {
            reason: RequestSkipReason::AlreadyVoted,
        } => {
            increment(&mut progress.not_required);
        }
        RequestOutcome::Failed { issue_id } => {
            progress.issue_id.get_or_insert(*issue_id);
            increment(&mut progress.failed);
        }
        RequestOutcome::Skipped {
            reason: RequestSkipReason::PermissionLost,
        } => {
            progress
                .issue_id
                .get_or_insert(issue_id.expect("Missing rejected action issue"));
            increment(&mut progress.failed);
        }
        RequestOutcome::Unknown { issue_id } => {
            progress.issue_id.get_or_insert(*issue_id);
            increment(&mut progress.unknown);
        }
    }
}
