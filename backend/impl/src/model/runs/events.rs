use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{EventId, RunMode},
        storage::RunStep,
    },
};

use crate::model::{events::append_storage_event, run_data::RunCheckpoint, EventLog};

pub(super) enum RequiredFactKind {
    StateChanged,
    RequestPrepared {
        request_id: u64,
    },
    AttemptStarted {
        request_id: u64,
        attempt: u64,
    },
    AttemptFinished {
        request_id: u64,
        attempt: u64,
    },
    AttemptNotSent {
        request_id: u64,
        attempt: u64,
    },
    IssueRecorded {
        issue_id: u64,
    },
    NeuronsObserved {
        request_id: u64,
        attempt: u64,
    },
    ProposalsObserved {
        request_id: u64,
        attempt: u64,
        start: u64,
    },
    PageRowsApplied {
        request_id: u64,
        attempt: u64,
        start: u64,
    },
    PageApplied {
        request_id: u64,
        attempt: u64,
    },
    InputLoadFinished {
        step: RunStep,
    },
    RulesResolved,
    VoteDecisions,
    RefreshDecisions,
    InputPosition,
    InputPageReceived,
    ActionRetriesReady,
}

// An operation-local obligation, not a predicted event address.
pub(super) struct RequiredFact(usize);

struct FactObligation {
    kind: RequiredFactKind,
    event_id: Option<EventId>,
}

pub(super) struct RunEventJournal<'a> {
    log: &'a EventLog,
    time: TimestampMillis,
    checkpoint: RunCheckpoint,
    required: Vec<FactObligation>,
    service_checkpoint: bool,
}

impl<'a> RunEventJournal<'a> {
    pub(super) fn new(log: &'a EventLog, time: TimestampMillis, checkpoint: RunCheckpoint) -> Self {
        Self {
            log,
            time,
            checkpoint,
            required: Vec::new(),
            service_checkpoint: false,
        }
    }

    pub(super) fn mark_service_checkpoint(&mut self) {
        self.service_checkpoint = true;
    }

    pub(super) fn require(&mut self, kind: RequiredFactKind) -> RequiredFact {
        let obligation = RequiredFact(self.required.len());
        self.required.push(FactObligation {
            kind,
            event_id: None,
        });
        obligation
    }

    pub(super) fn state_changed(
        &mut self,
        obligation: RequiredFact,
        step: RunStep,
        mode: RunMode,
    ) -> EventId {
        self.record(
            obligation,
            StorageEvent::RunStateChanged {
                run_id: self.checkpoint.run_id,
                revision: self.checkpoint.revision,
                step,
                mode,
            },
        )
    }

    pub(super) fn record(&mut self, obligation: RequiredFact, event: StorageEvent) -> EventId {
        let fact = self
            .required
            .get_mut(obligation.0)
            .expect("Unknown run fact obligation");
        assert!(
            fact.event_id.is_none(),
            "Run operation recorded its fact twice"
        );
        let valid = match (&fact.kind, &event) {
            (
                RequiredFactKind::StateChanged,
                StorageEvent::RunStateChanged {
                    run_id, revision, ..
                },
            ) => *run_id == self.checkpoint.run_id && *revision == self.checkpoint.revision,
            (
                RequiredFactKind::RequestPrepared {
                    request_id: expected,
                },
                StorageEvent::RequestPrepared {
                    run_id, request_id, ..
                },
            ) => *run_id == self.checkpoint.run_id && request_id == expected,
            (
                RequiredFactKind::AttemptStarted {
                    request_id: expected,
                    attempt: number,
                },
                StorageEvent::AttemptStarted {
                    run_id,
                    request_id,
                    attempt,
                    ..
                },
            ) => *run_id == self.checkpoint.run_id && request_id == expected && attempt == number,
            (
                RequiredFactKind::AttemptFinished {
                    request_id: expected,
                    attempt: number,
                },
                StorageEvent::AttemptFinished {
                    run_id,
                    request_id,
                    attempt,
                    ..
                },
            ) => *run_id == self.checkpoint.run_id && request_id == expected && attempt == number,
            (
                RequiredFactKind::AttemptNotSent {
                    request_id: expected,
                    attempt: number,
                },
                StorageEvent::AttemptNotSent {
                    run_id,
                    request_id,
                    attempt,
                    ..
                },
            ) => *run_id == self.checkpoint.run_id && request_id == expected && attempt == number,
            (
                RequiredFactKind::IssueRecorded { issue_id },
                StorageEvent::RunIssueRecorded { run_id, issue, .. },
            ) => *run_id == self.checkpoint.run_id && issue.id == *issue_id,
            (
                RequiredFactKind::NeuronsObserved {
                    request_id,
                    attempt,
                },
                StorageEvent::NeuronsObserved {
                    run_id,
                    request_id: actual,
                    attempt: number,
                    ..
                },
            ) => *run_id == self.checkpoint.run_id && actual == request_id && number == attempt,
            (
                RequiredFactKind::ProposalsObserved {
                    request_id,
                    attempt,
                    start,
                },
                StorageEvent::ProposalsObserved {
                    run_id,
                    request_id: actual,
                    attempt: number,
                    start: offset,
                    ..
                },
            ) => {
                *run_id == self.checkpoint.run_id
                    && actual == request_id
                    && number == attempt
                    && offset == start
            }
            (
                RequiredFactKind::PageRowsApplied {
                    request_id,
                    attempt,
                    start,
                },
                StorageEvent::PageRowsApplied {
                    run_id,
                    request_id: actual,
                    attempt: number,
                    start: offset,
                    ..
                },
            ) => {
                *run_id == self.checkpoint.run_id
                    && actual == request_id
                    && number == attempt
                    && offset == start
            }
            (
                RequiredFactKind::PageApplied {
                    request_id,
                    attempt,
                },
                StorageEvent::PageApplied {
                    run_id, progress, ..
                },
            ) => {
                *run_id == self.checkpoint.run_id
                    && progress.request_id == *request_id
                    && progress.attempt == *attempt
            }
            (
                RequiredFactKind::InputLoadFinished { step },
                StorageEvent::InputLoadFinished {
                    run_id,
                    step: actual,
                    ..
                },
            ) => {
                *run_id == self.checkpoint.run_id
                    && std::mem::discriminant(step) == std::mem::discriminant(actual)
            }
            (RequiredFactKind::RulesResolved, StorageEvent::RulesResolved { run_id, .. }) => {
                *run_id == self.checkpoint.run_id
            }
            (
                RequiredFactKind::VoteDecisions,
                StorageEvent::VoteDecisionsPrepared { run_id, .. },
            ) => *run_id == self.checkpoint.run_id,
            (
                RequiredFactKind::RefreshDecisions,
                StorageEvent::RefreshDecisionsPrepared { run_id, .. },
            ) => *run_id == self.checkpoint.run_id,
            (RequiredFactKind::InputPosition, StorageEvent::InputPositionSaved { run_id, .. })
            | (
                RequiredFactKind::InputPageReceived,
                StorageEvent::InputPageReceived { run_id, .. },
            )
            | (
                RequiredFactKind::ActionRetriesReady,
                StorageEvent::ActionRetriesReady { run_id, .. },
            ) => *run_id == self.checkpoint.run_id,
            _ => false,
        };
        assert!(valid, "Run fact does not satisfy its operation");
        let id = append_storage_event(self.log, self.time, event);
        fact.event_id = Some(id);
        id
    }

    pub(super) fn finish(self, wake_at: TimestampMillis, step: RunStep) {
        // Mutators can already have written stable rows. A regular Err here would commit
        // partial work; trap before saving the card, relying on IC message rollback.
        assert!(
            self.required.iter().all(|fact| fact.event_id.is_some()),
            "Run operation omitted a mandatory fact"
        );
        let RunCheckpoint { run_id, revision } = self.checkpoint;
        if self.required.is_empty() {
            assert!(
                self.service_checkpoint,
                "Run update has no recorded fact or service checkpoint"
            );
            append_storage_event(
                self.log,
                self.time,
                StorageEvent::CheckpointSaved {
                    run_id,
                    revision,
                    wake_at,
                    step,
                },
            );
        }
    }
}
