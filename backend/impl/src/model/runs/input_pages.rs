use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{
            CopyApplication, EventEntryRef, EventId, InputCursor, InputLoadOutcome,
            InputPageProgress, InputPosition, NeuronObservation, PageRowEffect, PendingRunAttempt,
            ProposalPageObservation, RulesResolution,
        },
        storage::RunStep,
    },
};

use super::{CBor, CompactCbor, RequiredFactKind, RunUpdate, RunsStorage};
use crate::model::run_data::*;

impl RunsStorage {
    pub fn get_neuron_source(&self, run_id: u64, neuron_id: u64) -> Option<EventEntryRef> {
        self.records
            .neuron_sources
            .get(&(run_id, neuron_id))
            .map(|source| source.0)
    }
    pub fn get_proposal_source(&self, run_id: u64, proposal_id: u64) -> Option<EventEntryRef> {
        self.records
            .proposal_sources
            .get(&(run_id, proposal_id))
            .map(|source| source.0)
    }

    #[cfg(test)]
    pub fn get_ballot_source(
        &self,
        run_id: u64,
        proposal_id: u64,
        neuron_id: u64,
    ) -> Option<EventEntryRef> {
        self.records
            .ballots
            .get(&(run_id, (proposal_id, neuron_id)))
            .map(|row| row.first_source)
    }
}

impl RunUpdate<'_> {
    fn successful_response(&self, request: RequestAttempt, row: &RequestRecord) -> EventId {
        self.successful_read_event(request, row)
            .expect("Input response must reference its successful attempt")
    }

    pub fn receive_input_page(
        &mut self,
        request: RequestAttempt,
        observations: usize,
        rows: usize,
        total_pages_available: Option<u64>,
    ) {
        let key = (self.card.identity.id, request.request_id);
        let mut row = self
            .records
            .requests
            .get(&key)
            .expect("Input request is missing")
            .0;
        assert!(
            row.events.page.is_none(),
            "Input response already registered"
        );
        let response_event_id = self.successful_response(request, &row);
        let progress = InputPageProgress {
            request_id: request.request_id,
            attempt: request.attempt,
            response_event_id,
            last_observation_event_id: None,
            last_applied_event_id: None,
            observed: 0,
            applied: 0,
            total_observations: observations as u64,
            total_rows: rows as u64,
            complete: false,
        };
        let fact = self.journal.require(RequiredFactKind::InputPageReceived);
        self.journal.record(
            fact,
            StorageEvent::InputPageReceived {
                run_id: key.0,
                progress,
                total_pages_available,
            },
        );
        row.events.page = Some(progress);
        self.records.requests.insert(key, CBor(row));
    }

    fn page_progress(&self, request: RequestAttempt) -> (RequestRecord, InputPageProgress) {
        let row = self
            .records
            .requests
            .get(&(self.card.identity.id, request.request_id))
            .expect("Input request is missing")
            .0;
        let progress = row.events.page.expect("Input response not registered");
        assert_eq!(
            progress.attempt, request.attempt,
            "Input response is from another attempt"
        );
        assert!(!progress.complete, "Input response already applied");
        (row, progress)
    }

    fn save_page_progress(&mut self, mut row: RequestRecord, progress: InputPageProgress) {
        row.events.page = Some(progress);
        self.records
            .requests
            .insert((self.card.identity.id, progress.request_id), CBor(row));
    }

    pub fn observe_neurons(
        &mut self,
        request: RequestAttempt,
        fetched_at: u64,
        entries: Vec<NeuronObservation>,
    ) -> EventId {
        let (row, mut progress) = self.page_progress(request);
        let count = entries.len() as u64;
        assert!(count != 0 && progress.observed + count <= progress.total_observations);
        assert!(
            entries
                .iter()
                .enumerate()
                .all(|(i, entry)| entry.position == progress.observed + i as u64),
            "Neuron observations must follow the source order"
        );
        let RequestAttempt {
            request_id,
            attempt,
        } = request;
        let fact = self.journal.require(RequiredFactKind::NeuronsObserved {
            request_id,
            attempt,
        });
        let id = self.journal.record(
            fact,
            StorageEvent::NeuronsObserved {
                run_id: self.card.identity.id,
                request_id,
                attempt,
                response_event_id: progress.response_event_id,
                fetched_at,
                previous_event_id: progress.last_observation_event_id,
                entries,
            },
        );
        progress.observed += count;
        progress.last_observation_event_id = Some(id);
        self.save_page_progress(row, progress);
        id
    }

    pub fn observe_proposals(
        &mut self,
        request: RequestAttempt,
        fetched_at: u64,
        start: usize,
        entries: Vec<ProposalPageObservation>,
    ) -> EventId {
        let (row, mut progress) = self.page_progress(request);
        let start = start as u64;
        let count = entries.len() as u64;
        assert_eq!(progress.observed, start);
        assert!(count != 0 && start + count <= progress.total_observations);
        let RequestAttempt {
            request_id,
            attempt,
        } = request;
        let fact = self.journal.require(RequiredFactKind::ProposalsObserved {
            request_id,
            attempt,
            start,
        });
        let id = self.journal.record(
            fact,
            StorageEvent::ProposalsObserved {
                run_id: self.card.identity.id,
                request_id,
                attempt,
                response_event_id: progress.response_event_id,
                fetched_at,
                previous_event_id: progress.last_observation_event_id,
                start,
                entries,
            },
        );
        progress.observed += count;
        progress.last_observation_event_id = Some(id);
        self.save_page_progress(row, progress);
        id
    }

    pub fn add_input_rows(&mut self, request: RequestAttempt, added: usize) {
        let (row, mut progress) = self.page_progress(request);
        assert_eq!(
            progress.applied, 0,
            "Cannot add rows after application started"
        );
        progress.total_rows = progress
            .total_rows
            .checked_add(added as u64)
            .expect("Input row count overflow");
        self.save_page_progress(row, progress);
    }

    pub fn apply_ballot_neuron(
        &mut self,
        neuron_id: u64,
        record: NeuronRecord,
        observed: EventEntryRef,
    ) -> PageRowEffect {
        let (inserted, detection_changed, _) = self.merge_neuron(neuron_id, record, observed);
        PageRowEffect::NeuronFromBallot {
            neuron_id,
            observed,
            inserted,
            detection_changed,
        }
    }

    pub fn apply_observed_proposal(
        &mut self,
        proposal_id: u64,
        record: ProposalRecord,
        observed: EventEntryRef,
        max_message_bytes: usize,
    ) -> PageRowEffect {
        let copy = self.merge_proposal(proposal_id, record, observed, max_message_bytes);
        PageRowEffect::Proposal { proposal_id, copy }
    }

    pub fn apply_observed_ballot(
        &mut self,
        proposal_id: u64,
        neuron_id: u64,
        record: BallotRecord,
        neuron: NeuronRecord,
        observed: EventEntryRef,
        max_message_bytes: usize,
    ) -> PageRowEffect {
        let connect_event_id = record.connect_event_id;
        let copy = self.merge_ballot(proposal_id, neuron_id, record, observed, max_message_bytes);
        let (neuron_inserted, neuron_detection_changed, _) =
            self.merge_neuron(neuron_id, neuron, observed);
        PageRowEffect::Ballot {
            proposal_id,
            neuron_id,
            copy,
            connect_event_id,
            neuron_inserted,
            neuron_detection_changed,
        }
    }

    fn merge_proposal(
        &mut self,
        proposal_id: u64,
        record: ProposalRecord,
        observed: EventEntryRef,
        max_message_bytes: usize,
    ) -> CopyApplication {
        let key = (self.card.identity.id, proposal_id);
        let previous_source = self
            .records
            .proposal_sources
            .get(&key)
            .map(|source| source.0);
        let previous = self.records.proposals.get(&key).map(|row| row.0);
        let inserted = previous.is_none();
        let (record, incoming_selected, changed, issue_event_id) = if let Some(previous) = previous
        {
            let issue = proposal_copy_issue(proposal_id, &previous, &record);
            let incoming_conflict = record.has_conflict;
            let previous_attempt = previous.source_attempt;
            let (mut merged, conflict, incoming_selected) = previous.merge_with_selection(record);
            let (issue_id, issue_event_id) = self.persist_copy_issue(issue, max_message_bytes);
            if conflict {
                merged.conflict_issue = merged.conflict_issue.or(issue_id);
            }
            let changed = conflict
                || issue_id.is_some()
                || incoming_conflict
                || merged.source_attempt != previous_attempt
                || incoming_selected;
            (merged, incoming_selected, changed, issue_event_id)
        } else {
            super::increment(&mut self.card.counts.proposals);
            (record, true, true, None)
        };
        let has_conflict = record.has_conflict;
        if changed {
            self.records.proposals.insert(key, CBor(record));
        }
        let selected = if incoming_selected {
            Some(observed)
        } else {
            previous_source
        };
        if incoming_selected {
            self.records.proposal_sources.insert(key, CBor(observed));
        }
        CopyApplication {
            observed,
            previous: previous_source,
            selected,
            inserted,
            changed,
            has_conflict,
            issue_event_id,
        }
    }

    fn merge_ballot(
        &mut self,
        proposal_id: u64,
        neuron_id: u64,
        record: BallotRecord,
        observed: EventEntryRef,
        max_message_bytes: usize,
    ) -> CopyApplication {
        let key = (self.card.identity.id, (proposal_id, neuron_id));
        let previous = self.records.ballots.get(&key).map(|row| row.0);
        let previous_source = previous.as_ref().map(|row| row.first_source);
        let inserted = previous.is_none();
        let (record, changed, issue_event_id) = if let Some(previous) = previous {
            let previous = previous.value;
            let issue = ballot_copy_issue(proposal_id, neuron_id, &previous, &record);
            let incoming_conflict = record.has_conflict;
            let (mut merged, conflict) = previous.merge(record);
            let (issue_id, issue_event_id) = self.persist_copy_issue(issue, max_message_bytes);
            merged.conflict_issue = merged.conflict_issue.or(issue_id);
            (merged, conflict || incoming_conflict, issue_event_id)
        } else {
            super::increment(&mut self.card.counts.ballots);
            if record.connect_event_id.is_some() {
                super::increment(&mut self.card.counts.connected_ballots);
            }
            (record, true, None)
        };
        let has_conflict = record.has_conflict;
        let first_source = previous_source.unwrap_or(observed);
        if changed {
            self.records.ballots.insert(
                key,
                CompactCbor(super::StoredBallot {
                    value: record,
                    first_source,
                }),
            );
        }
        let selected = Some(first_source);
        CopyApplication {
            observed,
            previous: previous_source,
            selected,
            inserted,
            changed,
            has_conflict,
            issue_event_id,
        }
    }

    fn persist_copy_issue(
        &mut self,
        issue: Option<RunIssue>,
        max_message_bytes: usize,
    ) -> (Option<u64>, Option<EventId>) {
        let Some(issue) = issue else {
            return (None, None);
        };
        let id = self.append_run_issue(issue, max_message_bytes);
        (Some(id), Some(self.issue_event_id(id)))
    }

    pub fn apply_observed_neuron(
        &mut self,
        neuron_id: u64,
        record: NeuronRecord,
        observed: EventEntryRef,
        canister: candid::Principal,
        now: u64,
    ) -> PageRowEffect {
        let key = (self.card.identity.id, neuron_id);
        let connected = record.connect_event_id.is_some();
        let previous_full_count = self.card.counts.full_neurons;
        let (inserted, detection_changed, full_changed) =
            self.merge_neuron(neuron_id, record, observed);
        if detection_changed {
            super::increment(&mut self.card.counts.neuron_page_ids);
        }
        if connected && full_changed {
            if self.card.counts.full_neurons != previous_full_count {
                super::increment(&mut self.card.counts.connected_full_neurons);
            }
            // A replacement is possible only when the previous timestamp was unusable.
            let selected = self
                .records
                .neurons
                .get(&key)
                .expect("Merged neuron is missing");
            if selected.is_refresh_candidate(canister, now) {
                super::increment(&mut self.card.counts.eligible_neurons);
            }
        }
        if full_changed {
            self.records.neuron_sources.insert(key, CBor(observed));
        }
        PageRowEffect::Neuron {
            neuron_id,
            observed,
            selected_full: self.records.neuron_sources.get(&key).map(|entry| entry.0),
            inserted,
            detection_changed,
            full_changed,
        }
    }

    pub fn apply_input_rows(
        &mut self,
        request: RequestAttempt,
        start: usize,
        count: usize,
        apply: impl FnOnce(&mut Self) -> Vec<PageRowEffect>,
    ) {
        let (row, mut progress) = self.page_progress(request);
        assert_eq!(progress.observed, progress.total_observations);
        assert_eq!(progress.applied, start as u64);
        let count = count as u64;
        assert!(count != 0 && progress.applied + count <= progress.total_rows);
        let RequestAttempt {
            request_id,
            attempt,
        } = request;
        let fact = self.journal.require(RequiredFactKind::PageRowsApplied {
            request_id,
            attempt,
            start: start as u64,
        });
        let rows = apply(self);
        assert_eq!(rows.len() as u64, count, "Missing input row effect");
        let id = self.journal.record(
            fact,
            StorageEvent::PageRowsApplied {
                run_id: self.card.identity.id,
                request_id,
                attempt,
                response_event_id: progress.response_event_id,
                previous_event_id: progress.last_applied_event_id,
                start: start as u64,
                rows,
            },
        );
        progress.applied += count;
        progress.last_applied_event_id = Some(id);
        self.save_page_progress(row, progress);
    }

    pub fn issue_event_id(&self, issue_id: u64) -> EventId {
        self.records
            .issues
            .get(&(self.card.identity.id, issue_id))
            .and_then(|issue| issue.event_id)
            .expect("Input issue is missing its event")
    }

    pub fn complete_input_page(
        &mut self,
        request: RequestAttempt,
        next_cursor: Option<InputCursor>,
        issue: Option<u64>,
    ) {
        let (row, mut progress) = self.page_progress(request);
        assert_eq!(progress.observed, progress.total_observations);
        assert_eq!(progress.applied, progress.total_rows);
        let RequestAttempt {
            request_id,
            attempt,
        } = request;
        let fact = self.journal.require(RequiredFactKind::PageApplied {
            request_id,
            attempt,
        });
        progress.complete = true;
        self.journal.record(
            fact,
            StorageEvent::PageApplied {
                run_id: self.card.identity.id,
                progress,
                next_cursor,
                incomplete_issue_event_id: issue.map(|id| self.issue_event_id(id)),
            },
        );
        self.save_page_progress(row, progress);
    }

    pub fn finish_input_load(&mut self, step: RunStep, issue: Option<u64>) {
        let result = issue.map_or(LoadResult::Complete, |issue_id| LoadResult::Incomplete {
            issue_id,
        });
        let outcome = issue.map_or(InputLoadOutcome::Complete, |id| {
            InputLoadOutcome::Incomplete {
                issue_event_id: self.issue_event_id(id),
            }
        });
        let fact = self
            .journal
            .require(RequiredFactKind::InputLoadFinished { step: step.clone() });
        match step {
            RunStep::FindNeurons { .. } => self.set_neuron_load(result),
            RunStep::FindProposals { .. } => self.set_proposal_load(result),
            _ => panic!("Not an input load step"),
        }
        self.journal.record(
            fact,
            StorageEvent::InputLoadFinished {
                run_id: self.card.identity.id,
                step,
                outcome,
                counts: self.card.counts.snapshot(),
            },
        );
    }

    pub fn resolve_rules(&mut self, rules: VotingPowerRules) {
        let resolution = match &rules {
            VotingPowerRules::NotRequired => RulesResolution::NotRequired,
            VotingPowerRules::Unavailable { issue_id } => RulesResolution::Unavailable {
                issue_event_id: self.issue_event_id(*issue_id),
            },
            VotingPowerRules::Loaded {
                source_attempt: (request_id, attempt),
                start_reducing_after_seconds,
                ..
            } => {
                let row = self
                    .records
                    .requests
                    .get(&(self.card.identity.id, *request_id))
                    .expect("Rules request missing")
                    .0;
                RulesResolution::Loaded {
                    start_reducing_after_seconds: *start_reducing_after_seconds,
                    response_event_id: self.successful_response(
                        RequestAttempt {
                            request_id: *request_id,
                            attempt: *attempt,
                        },
                        &row,
                    ),
                }
            }
            VotingPowerRules::NotLoaded | VotingPowerRules::Loading => {
                panic!("Rules are unresolved")
            }
        };
        let fact = self.journal.require(RequiredFactKind::RulesResolved);
        self.card.rules_event_id = Some(self.journal.record(
            fact,
            StorageEvent::RulesResolved {
                run_id: self.card.identity.id,
                resolution,
            },
        ));
        self.card.voting_power_rules = rules;
    }

    pub fn save_input_position(&mut self, next: RunPosition) {
        let (position, request) = match &next {
            RunPosition::FindNeurons(work) => (
                InputPosition::Neurons {
                    cursor: work.cursor,
                    applied: work.offset as u64,
                },
                work.request,
            ),
            RunPosition::FindProposals(work) => (
                InputPosition::Proposals {
                    before: work.before_proposal,
                    page_size: work.page_size,
                    classified: work.classification_offset as u64,
                    applied: work.offset as u64,
                    final_check: work.final_check.clone(),
                },
                work.request,
            ),
            RunPosition::LoadVotingPowerRules {
                request,
                after_neuron,
            } => (
                InputPosition::Rules {
                    after_neuron: *after_neuron,
                },
                *request,
            ),
            _ => panic!("Not an input position"),
        };
        let run_id = self.card.identity.id;
        let request = request.map(|request| {
            let row = self.records.requests.get(&(run_id, request.request_id));
            PendingRunAttempt {
                request_id: request.request_id,
                attempt: request.attempt,
                last_event_id: row
                    .as_ref()
                    .and_then(|row| row.events.last_attempt_event_id()),
                request_origin: row.and_then(|row| row.events.origin),
            }
        });
        let fact = self.journal.require(RequiredFactKind::InputPosition);
        self.journal.record(
            fact,
            StorageEvent::InputPositionSaved {
                run_id,
                position,
                request,
            },
        );
        self.card
            .work
            .as_mut()
            .expect("Input load has no work")
            .position = next;
    }

    pub fn save_neuron_issue_scan(&mut self, work: NeuronLoadWork) {
        self.set_input_position(RunPosition::FindNeurons(work));
        self.journal.mark_service_checkpoint();
    }

    pub fn set_input_position(&mut self, position: RunPosition) {
        let previous_step = self.card.step().expect("Active input load has no step");
        let work = self
            .card
            .work
            .as_mut()
            .expect("Active input load has no work");
        let previous_mode = work.execution.event_mode();
        work.position = position;
        work.execution = WorkExecution::Running;
        let mode_changed = previous_mode != work.execution.event_mode();
        let step = self.card.step().expect("Active input load has no step");
        if std::mem::discriminant(&previous_step) != std::mem::discriminant(&step) || mode_changed {
            let obligation = self.journal.require(RequiredFactKind::StateChanged);
            self.record_state_change(obligation);
        }
    }
}
