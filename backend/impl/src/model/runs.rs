use std::ops::Bound::{Excluded, Included};

use common_canister_impl::stable_structures::CBor;
use common_canister_types::TimestampMillis;
use contract_canister_api::types::storage::{LoadIssue, RunId, RunLoadResults};
use ic_stable_structures::{
    memory_manager::{MemoryId, MemoryManager},
    StableBTreeMap, StableCell, Storable,
};
use serde::{Deserialize, Serialize};

use super::{run_data::*, CompactCbor, EventLog, RM, VM};

mod actions;
pub(super) mod cleanup;
mod decisions;
mod events;
mod following_membership;
mod history;
mod input_pages;
mod reads;
mod report;
mod report_read;
mod results;
// Summarizes proposal reads, incomplete voting, and the next voting deadline for the scheduler.
#[allow(dead_code)]
pub(crate) mod schedule_inputs;

pub use decisions::decision_entry_size;

use contract_canister_api::types::events::{EventEntryRef, RequestOrigin};

use events::{RequiredFact, RequiredFactKind, RunEventJournal};
use history::{HistoryState, PendingEviction};

// IDs 0 and 1 are reserved for the former event log.
const RUN_CARDS_MEMORY_ID: u8 = 2;
const RUN_HISTORY_MEMORY_ID: u8 = 3;
const RUN_NEURONS_MEMORY_ID: u8 = 4;
const RUN_PROPOSALS_MEMORY_ID: u8 = 5;
const RUN_BALLOTS_MEMORY_ID: u8 = 6;
const RUN_REQUESTS_MEMORY_ID: u8 = 7;
const RUN_ATTEMPTS_MEMORY_ID: u8 = 8;
const RUN_ISSUES_MEMORY_ID: u8 = 9;
const RUN_READY_ACTIONS_MEMORY_ID: u8 = 10;
const RUN_ACTION_RETRIES_MEMORY_ID: u8 = 11;
const RUN_NEURON_SOURCES_MEMORY_ID: u8 = 12;
const RUN_PROPOSAL_SOURCES_MEMORY_ID: u8 = 13;
// Region 14 was used by the separate ballot source index and is reserved.
// 15 and 16 belong to the Connected and Blocked tables.
const COMPLETED_HISTORY_MEMORY_ID: u8 = 17;
const PARTIAL_HISTORY_MEMORY_ID: u8 = 18;
const FAILED_HISTORY_MEMORY_ID: u8 = 19;
const FOLLOWING_MEMBERSHIP_MEMORY_ID: u8 = 20;
const HISTORY_STATE_MEMORY_ID: u8 = 25;
const EVICTED_RUNS_MEMORY_ID: u8 = 27;
const FOLLOWING_BY_RUN_MEMORY_ID: u8 = 28;

// Tuple ordering is lexicographic; the leading run ID confines all report range reads.
type EntityKey = (RunId, u64);
type BallotKey = (RunId, (u64, u64)); // proposal ID, neuron ID
type AttemptKey = (RunId, (u64, u64)); // request ID, attempt number
type ReadyActionKey = (RunId, ActionPriority);
type ActionRetryKey = (RunId, (TimestampMillis, u64)); // retry time, request ID

pub struct RunsStorage {
    cards: StableBTreeMap<RunId, CBor<RunCard>, VM>,
    history: StableBTreeMap<u64, RunId, VM>,
    completed_history: StableBTreeMap<u64, RunId, VM>,
    partial_history: StableBTreeMap<u64, RunId, VM>,
    failed_history: StableBTreeMap<u64, RunId, VM>,
    history_state: StableCell<CBor<HistoryState>, VM>,
    evicted_runs: StableBTreeMap<RunId, CBor<PendingEviction>, VM>,
    following_membership: StableBTreeMap<(u64, RunId), CBor<following_membership::Membership>, VM>,
    following_by_run: StableBTreeMap<(RunId, u64), (), VM>,
    records: RunRecords,
}

struct RunRecords {
    neurons: StableBTreeMap<EntityKey, CBor<NeuronRecord>, VM>,
    neuron_sources: StableBTreeMap<EntityKey, CBor<EventEntryRef>, VM>,
    proposal_sources: StableBTreeMap<EntityKey, CBor<EventEntryRef>, VM>,
    proposals: StableBTreeMap<EntityKey, CBor<ProposalRecord>, VM>,
    ballots: StableBTreeMap<BallotKey, CompactCbor<StoredBallot>, VM>,
    requests: StableBTreeMap<EntityKey, CBor<RequestRecord>, VM>,
    attempts: StableBTreeMap<AttemptKey, CBor<AttemptRecord>, VM>,
    issues: StableBTreeMap<EntityKey, CBor<StoredIssue>, VM>,
    ready_actions: StableBTreeMap<ReadyActionKey, u64, VM>,
    action_retries: StableBTreeMap<ActionRetryKey, u64, VM>, // next attempt number
}

#[derive(Serialize, Deserialize)]
struct StoredBallot {
    value: BallotRecord,
    first_source: EventEntryRef,
}

#[derive(Clone)]
pub struct VotingProposal {
    pub reward_status: i32,
    pub has_conflict: bool,
    pub conflict_issue_event_id: Option<contract_canister_api::types::events::EventId>,
    pub deadline_timestamp_seconds: Option<u64>,
}

pub struct VoteInput {
    pub proposal_id: u64,
    pub neuron_id: u64,
    pub ballot: BallotRecord,
    pub first_source: EventEntryRef,
    pub proposal: Option<VotingProposal>,
}

pub enum NeuronIssueScan {
    Found(u64),
    ContinueAfter(u64),
    Exhausted,
}

pub struct PreparedVoteDecision {
    pub proposal_id: u64,
    pub neuron_id: u64,
    pub ballot: BallotRecord,
    pub request: Option<RequestRecord>,
}

impl PreparedVoteDecision {
    pub fn write_size(&self, run_id: RunId) -> usize {
        let ballot_key: BallotKey = (run_id, (self.proposal_id, self.neuron_id));
        let mut size = ballot_key.to_bytes().len() + CBor(self.ballot.clone()).to_bytes().len();
        if let Some(request) = &self.request {
            let Some(BallotDecision {
                outcome: VoteDecision::Required { request_id },
                ..
            }) = &self.ballot.decision
            else {
                panic!("Prepared vote has no request reference");
            };
            size += prepared_request_size(run_id, *request_id, request);
        }
        size
    }
}

pub struct PreparedRefreshDecision {
    pub neuron_id: u64,
    pub neuron: NeuronRecord,
    pub request: Option<RequestRecord>,
}

impl PreparedRefreshDecision {
    pub fn write_size(&self, run_id: RunId) -> usize {
        let mut size =
            (run_id, self.neuron_id).to_bytes().len() + CBor(self.neuron.clone()).to_bytes().len();
        if let Some(request) = &self.request {
            let Some(RefreshDecision {
                outcome: RefreshDecisionOutcome::Required { request_id },
                ..
            }) = &self.neuron.refresh_decision
            else {
                panic!("Prepared refresh has no request reference");
            };
            size += prepared_request_size(run_id, *request_id, request);
        }
        size
    }
}

fn prepared_request_size(run_id: RunId, request_id: u64, request: &RequestRecord) -> usize {
    let priority = request
        .kind
        .action_priority()
        .expect("Expected an action request");
    let attempt = AttemptRecord::Prepared {
        prepared_at: request.created_at,
    };
    let mut sized_request = request.clone();
    let entry = EventEntryRef {
        event_id: u64::MAX,
        entry_index: u64::MAX,
    };
    sized_request.events.origin = Some(match &request.kind {
        RequestKind::RegisterVote { .. } => RequestOrigin::VoteDecision {
            entry,
            connect_event_id: u64::MAX,
        },
        RequestKind::RefreshVotingPower { .. } => RequestOrigin::RefreshDecision {
            entry,
            connect_event_id: u64::MAX,
        },
        _ => unreachable!("Expected an action request"),
    });
    (run_id, request_id).to_bytes().len()
        + CBor(sized_request).to_bytes().len()
        + (run_id, (request_id, 1_u64)).to_bytes().len()
        + CBor(attempt).to_bytes().len()
        + (run_id, priority).to_bytes().len()
        + request_id.to_bytes().len()
}

#[derive(Debug)]
pub enum RunUpdateError {
    NotActivated,
    AlreadyRunning,
    StaleCheckpoint,
}

impl RunsStorage {
    pub fn open(manager: &MemoryManager<RM>) -> Self {
        let storage = Self {
            cards: StableBTreeMap::init(manager.get(MemoryId::new(RUN_CARDS_MEMORY_ID))),
            history: StableBTreeMap::init(manager.get(MemoryId::new(RUN_HISTORY_MEMORY_ID))),
            completed_history: StableBTreeMap::init(
                manager.get(MemoryId::new(COMPLETED_HISTORY_MEMORY_ID)),
            ),
            partial_history: StableBTreeMap::init(
                manager.get(MemoryId::new(PARTIAL_HISTORY_MEMORY_ID)),
            ),
            failed_history: StableBTreeMap::init(
                manager.get(MemoryId::new(FAILED_HISTORY_MEMORY_ID)),
            ),
            history_state: StableCell::init(
                manager.get(MemoryId::new(HISTORY_STATE_MEMORY_ID)),
                CBor(HistoryState::new()),
            ),
            evicted_runs: StableBTreeMap::init(manager.get(MemoryId::new(EVICTED_RUNS_MEMORY_ID))),
            following_membership: StableBTreeMap::init(
                manager.get(MemoryId::new(FOLLOWING_MEMBERSHIP_MEMORY_ID)),
            ),
            following_by_run: StableBTreeMap::init(
                manager.get(MemoryId::new(FOLLOWING_BY_RUN_MEMORY_ID)),
            ),
            records: RunRecords {
                neurons: StableBTreeMap::init(manager.get(MemoryId::new(RUN_NEURONS_MEMORY_ID))),
                proposals: StableBTreeMap::init(
                    manager.get(MemoryId::new(RUN_PROPOSALS_MEMORY_ID)),
                ),
                ballots: StableBTreeMap::init(manager.get(MemoryId::new(RUN_BALLOTS_MEMORY_ID))),
                requests: StableBTreeMap::init(manager.get(MemoryId::new(RUN_REQUESTS_MEMORY_ID))),
                attempts: StableBTreeMap::init(manager.get(MemoryId::new(RUN_ATTEMPTS_MEMORY_ID))),
                issues: StableBTreeMap::init(manager.get(MemoryId::new(RUN_ISSUES_MEMORY_ID))),
                neuron_sources: StableBTreeMap::init(
                    manager.get(MemoryId::new(RUN_NEURON_SOURCES_MEMORY_ID)),
                ),
                proposal_sources: StableBTreeMap::init(
                    manager.get(MemoryId::new(RUN_PROPOSAL_SOURCES_MEMORY_ID)),
                ),
                ready_actions: StableBTreeMap::init(
                    manager.get(MemoryId::new(RUN_READY_ACTIONS_MEMORY_ID)),
                ),
                action_retries: StableBTreeMap::init(
                    manager.get(MemoryId::new(RUN_ACTION_RETRIES_MEMORY_ID)),
                ),
            },
        };
        storage.verify_history_state();
        assert_eq!(
            storage.following_membership.len(),
            storage.following_by_run.len(),
            "Following indexes do not match",
        );
        storage
    }

    pub fn get(&self, run_id: RunId) -> Option<RunCard> {
        self.cards.get(&run_id).map(|card| card.0)
    }

    pub fn load_results(&self, card: &RunCard) -> RunLoadResults {
        card.load_results(|issue_id| self.issue_snapshot(card.identity.id, issue_id))
    }

    fn issue_snapshot(&self, run_id: RunId, issue_id: u64) -> LoadIssue {
        let issue = self
            .records
            .issues
            .get(&(run_id, issue_id))
            .expect("Missing run issue")
            .0
            .data;
        LoadIssue {
            time: issue.time,
            message: issue.message,
            truncated: issue.truncated,
        }
    }

    pub fn get_request(&self, run_id: RunId, request_id: u64) -> Option<RequestRecord> {
        self.records
            .requests
            .get(&(run_id, request_id))
            .map(|record| record.0)
    }

    pub fn get_neuron(&self, run_id: RunId, neuron_id: u64) -> Option<NeuronRecord> {
        self.records
            .neurons
            .get(&(run_id, neuron_id))
            .map(|record| record.0)
    }

    pub fn get_proposal(&self, run_id: RunId, proposal_id: u64) -> Option<ProposalRecord> {
        self.records
            .proposals
            .get(&(run_id, proposal_id))
            .map(|record| record.0)
    }

    pub fn get_ballot(
        &self,
        run_id: RunId,
        proposal_id: u64,
        neuron_id: u64,
    ) -> Option<BallotRecord> {
        self.records
            .ballots
            .get(&(run_id, (proposal_id, neuron_id)))
            .map(|record| record.0.value)
    }

    pub fn proposal_problem_inputs(
        &self,
        run_id: RunId,
        after: Option<u64>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<(u64, ProposalRecord)> {
        let start = match after {
            Some(id) => Excluded((run_id, id)),
            None => Included((run_id, 0)),
        };
        let mut rows = Vec::new();
        let mut bytes = 0;
        for entry in self
            .records
            .proposals
            .range((start, Included((run_id, u64::MAX))))
            .take(max_records)
        {
            if bytes >= max_bytes {
                break;
            }
            bytes += entry.key().to_bytes().len() + entry.value().to_bytes().len();
            rows.push((entry.key().1, entry.value().0));
        }
        rows
    }

    pub fn ballot_problem_inputs(
        &self,
        run_id: RunId,
        after: Option<(u64, u64)>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<((u64, u64), BallotRecord)> {
        let start = match after {
            Some(key) => Excluded((run_id, key)),
            None => Included((run_id, (0, 0))),
        };
        let mut rows = Vec::new();
        let mut bytes = 0;
        for entry in self
            .records
            .ballots
            .range((start, Included((run_id, (u64::MAX, u64::MAX)))))
            .take(max_records)
        {
            if bytes >= max_bytes {
                break;
            }
            let ballot = entry.value().0.value;
            // Keep the processing budget independent of the stored source reference.
            bytes += entry.key().to_bytes().len() + CompactCbor(&ballot).uncompressed_byte_len();
            rows.push((entry.key().1, ballot));
        }
        rows
    }

    pub fn vote_inputs(
        &self,
        run_id: RunId,
        after: Option<(u64, u64)>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<VoteInput> {
        let start = match after {
            Some(after) => Excluded((run_id, after)),
            None => Included((run_id, (0, 0))),
        };
        let end = Included((run_id, (u64::MAX, u64::MAX)));
        let mut inputs = Vec::new();
        let mut bytes = 0;
        let mut cached_proposal: Option<(u64, Option<VotingProposal>)> = None;
        for entry in self.records.ballots.range((start, end)).take(max_records) {
            if bytes >= max_bytes {
                break;
            }
            let key = *entry.key();
            let StoredBallot {
                value: ballot,
                first_source,
            } = entry.value().0;
            bytes += key.to_bytes().len() + CompactCbor(&ballot).uncompressed_byte_len();
            let (proposal_id, neuron_id) = key.1;
            if ballot.connect_event_id.is_none() {
                // Return the examined key for cursor progress without loading its proposal or conflict issue.
                inputs.push(VoteInput {
                    proposal_id,
                    neuron_id,
                    ballot,
                    first_source,
                    proposal: None,
                });
                continue;
            }
            if cached_proposal.as_ref().map(|(id, _)| *id) != Some(proposal_id) {
                let proposal = self.records.proposals.get(&(run_id, proposal_id));
                if let Some(record) = &proposal {
                    bytes += (run_id, proposal_id).to_bytes().len() + record.to_bytes().len();
                }
                cached_proposal = Some((
                    proposal_id,
                    proposal.map(|record| VotingProposal {
                        reward_status: record.reward_status,
                        has_conflict: record.has_conflict,
                        conflict_issue_event_id: record.conflict_issue.and_then(|id| {
                            let key = (run_id, id);
                            let issue = self.records.issues.get(&key)?;
                            bytes += key.to_bytes().len() + issue.to_bytes().len();
                            issue.event_id
                        }),
                        deadline_timestamp_seconds: record.deadline_timestamp_seconds,
                    }),
                ));
            }
            // A read may cross the budget by one input, bounded by the loader's record limit.
            // Only the compact projection survives; large proposal titles are not accumulated.
            inputs.push(VoteInput {
                proposal_id,
                neuron_id,
                ballot,
                first_source,
                proposal: cached_proposal
                    .as_ref()
                    .expect("Proposal was loaded")
                    .1
                    .clone(),
            });
        }
        inputs
    }

    pub fn next_ready_action(&self, run_id: RunId) -> Option<(ActionPriority, u64)> {
        self.get(run_id)?.work.as_ref()?;
        self.records
            .ready_actions
            .range((run_id, (0, 0, (0, 0)))..=(run_id, (1, u64::MAX, (u64::MAX, u64::MAX))))
            .next()
            .map(|entry| (entry.key().1, entry.value()))
    }

    pub fn refresh_inputs(
        &self,
        run_id: RunId,
        connected: impl Iterator<Item = (u64, u64)>,
        max_records: usize,
        max_bytes: usize,
    ) -> Vec<(u64, u64, Option<NeuronRecord>)> {
        let mut rows = Vec::new();
        let mut bytes = 0;
        for (neuron_id, connect_event_id) in connected.take(max_records) {
            if bytes >= max_bytes {
                break;
            }
            let key = (run_id, neuron_id);
            let row = self.records.neurons.get(&key);
            bytes += key.to_bytes().len()
                + (neuron_id, connect_event_id).to_bytes().len()
                + row.as_ref().map_or(0, |row| row.to_bytes().len());
            rows.push((neuron_id, connect_event_id, row.map(|row| row.0)));
        }
        rows
    }

    pub fn next_action_retry(&self, run_id: RunId) -> Option<(TimestampMillis, u64, u64)> {
        self.get(run_id)?.work.as_ref()?;
        self.records
            .action_retries
            .range((run_id, (0, 0))..=(run_id, (u64::MAX, u64::MAX)))
            .next()
            .map(|entry| (entry.key().1 .0, entry.key().1 .1, entry.value()))
    }

    pub(super) fn insert(&mut self, card: RunCard) {
        assert_eq!(card.identity.id, self.next_run_id(), "Unexpected run ID");
        assert!(
            card.finished.is_none() && card.work.is_some(),
            "Invalid new run"
        );
        let mut state = self.history_state.get().0;
        state.next_run_id = state.next_run_id.checked_add(1).expect("Run ID exhausted");
        assert!(
            self.cards.insert(card.identity.id, CBor(card)).is_none(),
            "Duplicate run ID"
        );
        self.history_state.set(CBor(state));
    }

    pub(super) fn update(
        &mut self,
        time: TimestampMillis,
        events: &EventLog,
        checkpoint: RunCheckpoint,
        update: impl FnOnce(&mut RunUpdate<'_>),
    ) -> Result<RunCheckpoint, RunUpdateError> {
        let mut card = self.checked_card(checkpoint)?;
        let revision = checkpoint
            .revision
            .checked_add(1)
            .expect("Run revision exhausted");
        // No fallible return or await after the first write: a trap rolls back rows and card together.
        {
            let next = RunCheckpoint {
                run_id: checkpoint.run_id,
                revision,
            };
            let mut operation = RunUpdate {
                card: &mut card,
                records: &mut self.records,
                journal: RunEventJournal::new(events, time, next),
            };
            update(&mut operation);
            let wake_at = operation
                .card
                .work
                .as_ref()
                .expect("Active run has no work")
                .wake_at;
            let step = operation.card.step().expect("Active run has no step");
            operation.journal.finish(wake_at, step);
        }
        card.work.as_mut().expect("Active run has no work").revision = revision;
        self.cards.insert(checkpoint.run_id, CBor(card));
        Ok(RunCheckpoint {
            run_id: checkpoint.run_id,
            revision,
        })
    }

    pub(super) fn checked_card(
        &self,
        checkpoint: RunCheckpoint,
    ) -> Result<RunCard, RunUpdateError> {
        let card = self
            .get(checkpoint.run_id)
            .ok_or(RunUpdateError::StaleCheckpoint)?;
        if card.finished.is_some() || card.checkpoint() != Some(checkpoint) {
            return Err(RunUpdateError::StaleCheckpoint);
        }
        Ok(card)
    }
}

pub struct RunUpdate<'a> {
    card: &'a mut RunCard,
    records: &'a mut RunRecords,
    journal: RunEventJournal<'a>,
}

impl RunUpdate<'_> {
    pub fn set_wake_at(&mut self, wake_at: TimestampMillis) {
        self.journal.mark_service_checkpoint();
        self.card
            .work
            .as_mut()
            .expect("Active run has no work")
            .wake_at = wake_at;
    }

    fn record_state_change(&mut self, obligation: RequiredFact) {
        let step = self.card.step().expect("Active run has no step");
        let mode = self
            .card
            .work
            .as_ref()
            .expect("Active run has no work")
            .execution
            .event_mode();
        self.journal.state_changed(obligation, step, mode);
    }

    pub fn set_processor_issue(&mut self, issue_id: u64) {
        self.card.processor_issue = Some(issue_id);
    }

    pub fn set_neuron_load(&mut self, result: LoadResult) {
        self.card.neurons = result;
        self.card.refresh.no_actions_required = self.card.confirmed_no_actions(ActionPart::Refresh);
    }

    pub fn mark_proposal_pages_complete(&mut self, observed_at: TimestampMillis) {
        // Committed with the final PageApplied fact, before the report data-quality scan.
        self.card.proposal_pages_completed_at = Some(observed_at);
    }

    pub fn set_proposal_load(&mut self, result: LoadResult) {
        self.card.proposals = result;
        self.card.voting.no_actions_required = self.card.confirmed_no_actions(ActionPart::Voting);
    }

    fn merge_neuron(
        &mut self,
        neuron_id: u64,
        mut record: NeuronRecord,
        observed: EventEntryRef,
    ) -> (bool, bool, bool) {
        let mut inserted = false;
        let detection_changed;
        let mut full_changed = false;
        let key = (self.card.identity.id, neuron_id);
        if let Some(old) = self.records.neurons.get(&key) {
            let mut old = old.0;
            detection_changed = (!old.found_in_neuron_page && record.found_in_neuron_page)
                || (!old.found_in_ballot && record.found_in_ballot);
            old.connect_event_id = old.connect_event_id.or(record.connect_event_id);
            old.found_in_neuron_page |= record.found_in_neuron_page;
            old.found_in_ballot |= record.found_in_ballot;
            match (&old.full, record.full.take()) {
                (None, Some(full)) => {
                    full_changed = true;
                    if !full.is_valid() {
                        increment(&mut self.card.counts.invalid_full_neurons);
                    }
                    old.full = Some(full);
                    increment(&mut self.card.counts.full_neurons);
                }
                (Some(previous), Some(full)) if !previous.is_valid() && full.is_valid() => {
                    full_changed = true;
                    // Replace an unusable snapshot with one coherent response, never mix its fields.
                    self.card.counts.invalid_full_neurons = self
                        .card
                        .counts
                        .invalid_full_neurons
                        .checked_sub(1)
                        .expect("Invalid neuron count underflow");
                    old.full = Some(full);
                }
                _ => {}
            }
            if !detection_changed && !full_changed {
                return (false, false, false);
            }
            record = old;
        } else {
            inserted = true;
            detection_changed = true;
            record.discovery_source = Some(observed);
            full_changed = record.full.is_some();
            increment(&mut self.card.counts.neurons);
            if record.full.is_some() {
                increment(&mut self.card.counts.full_neurons);
            }
            if record.full.as_ref().is_some_and(|full| !full.is_valid()) {
                increment(&mut self.card.counts.invalid_full_neurons);
            }
        }
        self.records.neurons.insert(key, CBor(record));
        (inserted, detection_changed, full_changed)
    }

    pub fn counts(&self) -> &RecordCounts {
        &self.card.counts
    }

    pub fn scan_neuron_input_issues(
        &self,
        after: Option<u64>,
        max_records: usize,
        max_bytes: usize,
    ) -> NeuronIssueScan {
        use contract_canister_api::types::neuron::NeuronInputProblem;

        let run_id = self.card.identity.id;
        let start = after.map_or(Included((run_id, 0)), |id| Excluded((run_id, id)));
        let mut last = None;
        let mut bytes = 0;
        for entry in self
            .records
            .issues
            .range((start, Included((run_id, u64::MAX))))
            .take(max_records)
        {
            if bytes >= max_bytes {
                break;
            }
            let issue = entry.value();
            let id = entry.key().1;
            last = Some(id);
            bytes += entry.key().to_bytes().len() + issue.to_bytes().len();
            let IssueScope::NeuronInput { neuron_id, problem } = &issue.scope else {
                continue;
            };
            let key = (run_id, *neuron_id);
            let Some(neuron) = self.records.neurons.get(&key) else {
                continue;
            };
            bytes += key.to_bytes().len() + neuron.to_bytes().len();
            let unresolved = match problem {
                NeuronInputProblem::MissingFullRecord => {
                    neuron.0.found_in_neuron_page && neuron.0.full.is_none()
                }
                NeuronInputProblem::InvalidRefreshTimestamp => {
                    neuron.0.full.as_ref().is_some_and(|full| {
                        !full.is_valid() && issue.source_attempt == Some(full.source_attempt)
                    })
                }
            };
            if unresolved {
                return NeuronIssueScan::Found(id);
            }
        }
        last.map_or(NeuronIssueScan::Exhausted, NeuronIssueScan::ContinueAfter)
    }

    pub fn metadata_size(&self) -> usize {
        CBor(self.card.clone()).to_bytes().len()
    }

    fn save_vote_decision(&mut self, prepared: PreparedVoteDecision) {
        let run_id = self.card.identity.id;
        let key = (run_id, (prepared.proposal_id, prepared.neuron_id));
        let previous = self.records.ballots.get(&key).expect("Missing ballot");
        if previous.value.decision.is_some() {
            return;
        }
        let decision = prepared
            .ballot
            .decision
            .as_ref()
            .expect("Missing ballot decision");
        match &decision.outcome {
            VoteDecision::Required { request_id } => {
                let request = prepared.request.expect("Missing vote request");
                let priority = request
                    .kind
                    .action_priority()
                    .expect("Expected an action request");
                assert_eq!(
                    priority.2,
                    (prepared.proposal_id, prepared.neuron_id),
                    "Unexpected vote priority"
                );
                self.prepare_action_request(*request_id, request);
                increment(&mut self.card.voting.required);
            }
            VoteDecision::NotRequired(_) => {
                assert!(
                    prepared.request.is_none(),
                    "A skipped ballot cannot create a request"
                );
                increment(&mut self.card.voting.not_required);
            }
            VoteDecision::Unavailable(_) => {
                assert!(
                    prepared.request.is_none(),
                    "Unavailable data cannot create a request"
                );
                increment(&mut self.card.voting.unavailable);
            }
        }
        self.records.ballots.insert(
            key,
            CompactCbor(StoredBallot {
                value: prepared.ballot,
                first_source: previous.first_source,
            }),
        );
    }

    pub fn finish_vote_preparation(&mut self) {
        if self.card.voting.preparation_complete {
            return;
        }
        let progress = &mut self.card.voting;
        let considered = progress
            .required
            .checked_add(progress.not_required)
            .and_then(|count| count.checked_add(progress.unavailable))
            .expect("Decision count overflow");
        assert_eq!(
            considered, self.card.counts.connected_ballots,
            "Vote preparation skipped Connected ballots"
        );
        let obligation = self.journal.require(RequiredFactKind::StateChanged);
        progress.preparation_complete = true;
        self.card.voting.no_actions_required = self.card.confirmed_no_actions(ActionPart::Voting);
        let work = self.card.work.as_mut().expect("Active run has no work");
        work.position = RunPosition::CastFallbackVotes;
        work.execution = WorkExecution::Running;
        self.record_state_change(obligation);
    }

    fn save_refresh_decision(&mut self, prepared: PreparedRefreshDecision) {
        let key = (self.card.identity.id, prepared.neuron_id);
        if let Some(previous) = self.records.neurons.get(&key) {
            if previous.refresh_decision.is_some() {
                return;
            }
        } else {
            // Connected ID absent from both NNS traversals still owns a historical Following row.
            increment(&mut self.card.counts.neurons);
        }
        let decision = prepared
            .neuron
            .refresh_decision
            .as_ref()
            .expect("Missing refresh decision");
        match &decision.outcome {
            RefreshDecisionOutcome::Required { request_id } => {
                let request = prepared.request.expect("Missing refresh request");
                assert!(
                    matches!(request.kind, RequestKind::RefreshVotingPower { neuron_id }
                    if neuron_id == prepared.neuron_id),
                    "Unexpected refresh request"
                );
                self.prepare_action_request(*request_id, request);
                increment(&mut self.card.refresh.required);
            }
            outcome => {
                assert!(
                    prepared.request.is_none(),
                    "A refresh skip cannot create a request"
                );
                match outcome {
                    RefreshDecisionOutcome::NotRequired(_) => {
                        increment(&mut self.card.refresh.not_required)
                    }
                    RefreshDecisionOutcome::NotApplicable => {
                        increment(&mut self.card.refresh.not_applicable)
                    }
                    RefreshDecisionOutcome::Unavailable(_) => {
                        increment(&mut self.card.refresh.unavailable)
                    }
                    RefreshDecisionOutcome::Required { .. } => unreachable!(),
                }
            }
        }
        self.records.neurons.insert(key, CBor(prepared.neuron));
    }

    pub fn finish_refresh_preparation(&mut self) {
        if self.card.refresh.preparation_complete {
            return;
        }
        let progress = &mut self.card.refresh;
        let considered = progress
            .required
            .checked_add(progress.not_required)
            .and_then(|count| count.checked_add(progress.unavailable))
            .and_then(|count| count.checked_add(progress.not_applicable))
            .expect("Decision count overflow");
        assert_eq!(
            considered, self.card.counts.connected_count,
            "Refresh preparation skipped Connected neurons"
        );
        let obligation = self.journal.require(RequiredFactKind::StateChanged);
        progress.preparation_complete = true;
        self.card.refresh.no_actions_required = self.card.confirmed_no_actions(ActionPart::Refresh);
        let work = self.card.work.as_mut().expect("Active run has no work");
        work.position = RunPosition::RefreshVotingPower;
        work.execution = WorkExecution::Running;
        self.record_state_change(obligation);
    }

    fn prepare_action_request(&mut self, request_id: u64, request: RequestRecord) {
        let priority = request
            .kind
            .action_priority()
            .expect("Expected an action request");
        let time = request.created_at;
        assert_eq!(
            request_id, self.card.counts.requests,
            "Unexpected request ID"
        );
        let key = (self.card.identity.id, request_id);
        assert!(
            self.records.requests.insert(key, CBor(request)).is_none(),
            "Duplicate action request"
        );
        increment(&mut self.card.counts.requests);
        assert!(
            self.records
                .attempts
                .insert(
                    (key.0, (request_id, 1)),
                    CBor(AttemptRecord::Prepared { prepared_at: time })
                )
                .is_none(),
            "Duplicate first attempt"
        );
        increment(&mut self.card.counts.attempts);
        assert!(
            self.records
                .ready_actions
                .insert((self.card.identity.id, priority), request_id)
                .is_none(),
            "Duplicate ready action"
        );
    }

    pub fn insert_attempt(
        &mut self,
        request_id: u64,
        attempt: u64,
        prepared_at: TimestampMillis,
    ) -> bool {
        let run_id = self.card.identity.id;
        assert!(
            attempt > 0 && self.records.requests.contains_key(&(run_id, request_id)),
            "Invalid attempt"
        );
        let key = (run_id, (request_id, attempt));
        if self.records.attempts.contains_key(&key) {
            return false;
        }
        self.records
            .attempts
            .insert(key, CBor(AttemptRecord::Prepared { prepared_at }));
        increment(&mut self.card.counts.attempts);
        true
    }

    pub fn start_attempt(&mut self, request: RequestAttempt, time: TimestampMillis) {
        let run_id = self.card.identity.id;
        let request_key = (run_id, request.request_id);
        let mut row = self
            .records
            .requests
            .get(&request_key)
            .expect("Missing request")
            .0;
        assert!(
            matches!(row.state, RequestState::Prepared)
                || matches!(row.state, RequestState::WaitingRetry { next_attempt, retry_at }
                if next_attempt == request.attempt && time >= retry_at),
            "Request is not ready"
        );
        let key = (run_id, (request.request_id, request.attempt));
        let prepared_at = match self.records.attempts.get(&key).expect("Missing attempt").0 {
            AttemptRecord::Prepared { prepared_at } => prepared_at,
            _ => panic!("Attempt has already been sent"),
        };
        let request_origin = self.action_origin(&row);
        let previous_attempt_event_id = self.previous_action_attempt(request, &row);
        let fact = self.journal.require(RequiredFactKind::AttemptStarted {
            request_id: request.request_id,
            attempt: request.attempt,
        });
        let event_id = self.journal.record(
            fact,
            contract_canister_api::get_storage_events::StorageEvent::AttemptStarted {
                run_id,
                request_id: request.request_id,
                attempt: request.attempt,
                request_origin,
                previous_attempt_event_id,
            },
        );
        row.events.last_attempt = Some(AttemptEventRef {
            id: event_id,
            attempt: request.attempt,
            kind: AttemptEventKind::Started,
        });
        if let Some(priority) = row.kind.action_priority() {
            self.records.ready_actions.remove(&(run_id, priority));
            if let RequestState::WaitingRetry { retry_at, .. } = row.state {
                self.records
                    .action_retries
                    .remove(&(run_id, (retry_at, request.request_id)));
            }
            let (part, _) = row.kind.action().expect("Expected an action");
            if matches!(row.state, RequestState::WaitingRetry { .. })
                && row.uncertain_effect.is_some()
            {
                let progress = self.part_mut(part);
                progress.pending_uncertain = progress
                    .pending_uncertain
                    .checked_sub(1)
                    .expect("Uncertain action count underflow");
            }
            increment(&mut self.part_mut(part).in_flight);
            self.card
                .work
                .as_mut()
                .expect("Action has no work")
                .pending_actions
                .push(request);
        }
        self.records.attempts.insert(
            key,
            CBor(AttemptRecord::AwaitingReply {
                prepared_at,
                sent_at: time,
            }),
        );
        row.state = RequestState::AwaitingReply {
            attempt: request.attempt,
        };
        self.records.requests.insert(request_key, CBor(row));
    }

    pub fn finish_attempt(
        &mut self,
        request: RequestAttempt,
        time: TimestampMillis,
        sent: bool,
        effect_unknown: bool,
        outcome: AttemptOutcome,
        state: RequestState,
    ) {
        let run_id = self.card.identity.id;
        let request_key = (run_id, request.request_id);
        let mut row = self
            .records
            .requests
            .get(&request_key)
            .expect("Missing request")
            .0;
        assert!(
            matches!(row.state, RequestState::AwaitingReply { attempt } if attempt == request.attempt),
            "Reply does not belong to the current attempt"
        );
        let key = (run_id, (request.request_id, request.attempt));
        let (prepared_at, sent_at) =
            match self.records.attempts.get(&key).expect("Missing attempt").0 {
                AttemptRecord::AwaitingReply {
                    prepared_at,
                    sent_at,
                } => (prepared_at, sent.then_some(sent_at)),
                _ => panic!("Attempt has already completed"),
            };
        self.records.attempts.insert(
            key,
            CBor(AttemptRecord::Finished {
                prepared_at,
                sent_at,
                finished_at: time,
                outcome,
                effect_unknown,
            }),
        );
        if row.kind.action_priority().is_some() {
            if let RequestState::WaitingRetry {
                next_attempt,
                retry_at,
            } = &state
            {
                self.records
                    .action_retries
                    .insert((run_id, (*retry_at, request.request_id)), *next_attempt);
            }
        }
        row.state = state;
        self.records.requests.insert(request_key, CBor(row));
    }

    pub fn append_action_issue(&mut self, mut issue: RunIssue, max_message_bytes: usize) -> u64 {
        issue.limit_message(max_message_bytes);
        let issue_id = self.card.counts.issues;
        self.records.issues.insert(
            (self.card.identity.id, issue_id),
            CBor(StoredIssue {
                data: issue,
                event_id: None,
            }),
        );
        increment(&mut self.card.counts.issues);
        issue_id
    }
}

fn increment(counter: &mut u64) {
    *counter = counter.checked_add(1).expect("Run counter exhausted");
}
