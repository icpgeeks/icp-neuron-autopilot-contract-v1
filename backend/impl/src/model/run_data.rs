use candid::Principal;
use common_canister_impl::stable_structures::CBor;
use common_canister_types::TimestampMillis;
use contract_canister_api::types::neuron::{NeuronInputProblem, NeuronPageCursor};
use contract_canister_api::types::storage::{
    ActionProgress, ActiveRun, DataLoadProgress, DataLoadState, FallbackVote, FinishedRun,
    LoadIssue, ProcessingError, RulesLoadState, RunActionResults, RunExecution, RunId, RunIdentity,
    RunLoadResults, RunOutcome, RunPartOutcome, RunStep, RunTerminationReason,
};
use contract_canister_api::types::{
    events::{
        EventEntryRef, EventId, InputPageProgress, ProposalObservation, ReadRequestParameters,
        RequestOrigin, RunMode, RunPartTotals,
    },
    report::ReportCounts,
};
use ic_stable_structures::Storable;
use serde::{Deserialize, Serialize};

use crate::text::truncate_utf8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunCheckpoint {
    pub run_id: RunId,
    pub revision: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RunCard {
    pub identity: RunIdentity,
    pub started_event_id: EventId,
    pub first_connected_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_time: Option<TimestampMillis>,
    pub fallback_vote: FallbackVote,
    pub fallback_window_millis: u64,
    pub refresh_window_permyriad: u64,
    pub counts: RecordCounts,
    pub neurons: LoadResult,
    pub proposals: LoadResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_pages_completed_at: Option<TimestampMillis>,
    pub voting_power_rules: VotingPowerRules,
    pub rules_event_id: Option<EventId>,
    pub voting: PartProgress,
    pub refresh: PartProgress,
    pub processor_issue: Option<u64>,
    pub finished: Option<RunFinish>,
    pub work: Option<RunWork>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct RecordCounts {
    pub neuron_page_ids: u64,
    pub connected_full_neurons: u64,
    pub connected_count: u64,
    pub eligible_neurons: u64,
    pub neurons: u64,
    pub full_neurons: u64,
    pub invalid_full_neurons: u64,
    pub proposals: u64,
    pub ballots: u64,
    pub connected_ballots: u64,
    pub requests: u64,
    pub attempts: u64,
    pub issues: u64,
}

impl RecordCounts {
    pub fn snapshot(&self) -> ReportCounts {
        ReportCounts {
            connected_count: self.connected_count,
            eligible_neurons: self.eligible_neurons,
            neurons: self.neurons,
            full_neurons: self.full_neurons,
            invalid_full_neurons: self.invalid_full_neurons,
            proposals: self.proposals,
            ballots: self.ballots,
            requests: self.requests,
            attempts: self.attempts,
            issues: self.issues,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub enum LoadResult {
    #[default]
    NotStarted,
    Loading,
    Complete,
    Incomplete {
        issue_id: u64,
    },
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub enum VotingPowerRules {
    #[default]
    NotLoaded,
    Loading,
    NotRequired,
    Loaded {
        fetched_at: TimestampMillis,
        source_attempt: (u64, u64),
        start_reducing_after_seconds: u64,
    },
    Unavailable {
        issue_id: u64,
    },
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct PartProgress {
    pub preparation_complete: bool,
    pub required: u64,
    pub processed: u64,
    pub succeeded: u64,
    pub not_required: u64,
    pub failed: u64,
    pub unknown: u64,
    pub unavailable: u64,
    pub not_applicable: u64,
    pub in_flight: u64,
    pub pending_uncertain: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_voting_deadline_seconds: Option<u64>,
    #[serde(default)]
    pub uncertain_voting_deadline: bool,
    pub issue_id: Option<u64>,
    pub no_actions_required: bool,
}

impl PartProgress {
    pub fn totals(&self) -> RunPartTotals {
        RunPartTotals {
            preparation_complete: self.preparation_complete,
            required: self.required,
            processed: self.processed,
            succeeded: self.succeeded,
            not_required: self.not_required,
            failed: self.failed,
            unknown: self.unknown,
            unavailable: self.unavailable,
            not_applicable: self.not_applicable,
            in_flight: self.in_flight,
            pending_uncertain: self.pending_uncertain,
            no_actions_required: self.no_actions_required,
        }
    }

    pub fn has_useful_result(&self) -> bool {
        self.succeeded > 0 || self.not_required > 0 || self.no_actions_required
    }

    pub(crate) fn action_progress(&self) -> ActionProgress {
        ActionProgress {
            total: self.required,
            processed: self.processed,
            succeeded: self.succeeded,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RunFinish {
    pub finished_at: TimestampMillis,
    pub outcome: RunOutcome,
    pub voting: RunPartOutcome,
    pub refresh: RunPartOutcome,
    pub termination_reason: Option<RunTerminationReason>,
    pub last_step: RunStep,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RunWork {
    pub revision: u64,
    pub position: RunPosition,
    pub execution: WorkExecution,
    pub wake_at: TimestampMillis,
    #[serde(default)]
    pub pending_actions: Vec<RequestAttempt>,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RunPosition {
    FindNeurons(NeuronLoadWork),
    LoadVotingPowerRules {
        request: Option<RequestAttempt>,
        after_neuron: Option<u64>,
    },
    FindProposals(ProposalLoadWork),
    PrepareActions {
        after_ballot: Option<(u64, u64)>,
    },
    CastFallbackVotes,
    PrepareRefresh {
        after_neuron: Option<u64>,
    },
    RefreshVotingPower,
    SaveReport,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct NeuronLoadWork {
    pub cursor: NeuronPageCursor,
    pub connected: ConnectedNeuronLoad,
    pub request: Option<RequestAttempt>,
    pub first_issue: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_input_issue: Option<u64>,
    pub incomplete_issue: Option<u64>,
    pub buffered: bool,
    pub offset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_issue_scan: Option<NeuronIssueCursor>,
}

impl NeuronLoadWork {
    pub fn new(page_size: u64) -> Self {
        Self {
            cursor: NeuronPageCursor {
                page_number: 0,
                page_size,
            },
            connected: ConnectedNeuronLoad::default(),
            request: None,
            first_issue: None,
            first_input_issue: None,
            incomplete_issue: None,
            buffered: false,
            offset: 0,
            final_issue_scan: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct ConnectedNeuronLoad {
    pub after: Option<u64>,
    // The last entry is the next request. The total is bounded by one original batch.
    pub pending: Vec<Vec<u64>>,
}

impl ConnectedNeuronLoad {
    pub fn finish_part(&mut self, split: bool) {
        let mut ids = self.pending.pop().expect("Connected request has no IDs");
        if split && ids.len() > 1 {
            let right = ids.split_off(ids.len() / 2);
            self.pending.push(right);
            self.pending.push(ids);
        } else if self.pending.is_empty() {
            self.after = ids.last().copied();
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct NeuronIssueCursor {
    pub after: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct RequestAttempt {
    pub request_id: u64,
    pub attempt: u64,
}

pub struct BufferedNeuronPage {
    pub run_id: RunId,
    pub request: RequestAttempt,
    pub fetched_at: TimestampMillis,
    pub page: crate::components::governance::connected::ObservedNeuronPage,
    pub observation_refs: std::cell::RefCell<Vec<EventEntryRef>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ProposalLoadWork {
    pub before_proposal: Option<u64>,
    pub page_size: u64,
    pub request: Option<RequestAttempt>,
    pub incomplete_issue: Option<u64>,
    pub buffered: bool,
    pub offset: usize,
    pub classification_offset: usize,
    pub page_issue_start: Option<u64>,
    pub final_check: Option<ProposalFinalCheck>,
}

impl ProposalLoadWork {
    pub fn new(page_size: u64) -> Self {
        Self {
            before_proposal: None,
            page_size,
            request: None,
            incomplete_issue: None,
            buffered: false,
            offset: 0,
            classification_offset: 0,
            page_issue_start: None,
            final_check: None,
        }
    }
}

pub use contract_canister_api::types::events::ProposalFinalCheck;

#[derive(Clone)]
pub struct BufferedProposalPage {
    pub run_id: RunId,
    pub request: RequestAttempt,
    pub fetched_at: TimestampMillis,
    pub before: Option<u64>,
    pub rows: Vec<ProposalPageRow>,
    pub source_proposal_ids: Vec<Option<u64>>,
    pub observations: std::rc::Rc<ProposalPageSources>,
    pub classification_issue_sources: Vec<Vec<usize>>,
    pub source_is_new: Vec<bool>,
    pub classified: bool,
    pub next_before: Option<u64>,
    pub empty: bool,
    pub cursor_valid: bool,
}

#[derive(Default)]
pub struct ProposalPageSources {
    pub entries: Vec<PendingProposalObservation>,
    pub references: std::cell::RefCell<Vec<EventEntryRef>>,
    pub proposal_entries: Vec<usize>,
    pub proposals: std::collections::BTreeMap<u64, usize>,
    pub ballots: std::collections::BTreeMap<(u64, u64), usize>,
    pub unassociated_neurons: std::collections::BTreeMap<u64, usize>,
    pub issues: Vec<Vec<usize>>,
}

pub enum PendingProposalObservation {
    Proposal(ProposalObservation),
    Ballot {
        parent: usize,
        position: u64,
        neuron_id: u64,
        vote: i32,
        voting_power: u64,
    },
}

#[derive(Clone)]
pub enum ProposalPageRow {
    Proposal {
        proposal_id: u64,
        record: ProposalRecord,
    },
    Ballot {
        proposal_id: u64,
        neuron_id: u64,
        record: BallotRecord,
    },
    Neuron {
        neuron_id: u64,
    },
    Issue(RunIssue),
    TraversalIssue(RunIssue),
}

#[derive(Serialize, Deserialize, Clone)]
pub enum WorkExecution {
    Running,
    WaitingRetry {
        request_id: u64,
        next_attempt: u64,
        error: ProcessingError,
    },
    FinishingWithError {
        pending_requests: u64,
        error: ProcessingError,
    },
}

impl WorkExecution {
    pub fn event_mode(&self) -> RunMode {
        match self {
            Self::Running => RunMode::Running,
            Self::WaitingRetry {
                request_id,
                next_attempt,
                ..
            } => RunMode::WaitingRetry {
                request_id: *request_id,
                next_attempt: *next_attempt,
            },
            Self::FinishingWithError {
                pending_requests, ..
            } => RunMode::FinishingWithError {
                pending_requests: *pending_requests,
            },
        }
    }
}

impl RunCard {
    pub fn part(&self, part: ActionPart) -> &PartProgress {
        match part {
            ActionPart::Voting => &self.voting,
            ActionPart::Refresh => &self.refresh,
        }
    }

    pub fn checkpoint(&self) -> Option<RunCheckpoint> {
        self.work.as_ref().map(|work| RunCheckpoint {
            run_id: self.identity.id,
            revision: work.revision,
        })
    }

    pub fn step(&self) -> Option<RunStep> {
        self.work.as_ref().map(|work| match &work.position {
            RunPosition::FindNeurons(_) => RunStep::FindNeurons {
                loaded: self.counts.connected_full_neurons,
            },
            RunPosition::LoadVotingPowerRules { .. } => RunStep::LoadVotingPowerRules,
            RunPosition::FindProposals(_) => RunStep::FindProposals {
                loaded: self.counts.proposals,
            },
            RunPosition::PrepareActions { .. } => RunStep::PrepareActions,
            RunPosition::CastFallbackVotes => {
                RunStep::CastFallbackVotes(self.voting.action_progress())
            }
            RunPosition::PrepareRefresh { .. } => RunStep::ConfirmFollowing(None),
            RunPosition::RefreshVotingPower => {
                RunStep::ConfirmFollowing(Some(self.refresh.action_progress()))
            }
            RunPosition::SaveReport => RunStep::SaveReport,
        })
    }

    pub fn active_snapshot(
        &self,
        now: TimestampMillis,
        load_results: RunLoadResults,
        action_results: RunActionResults,
    ) -> Option<ActiveRun> {
        let work = self.work.as_ref()?;
        let execution = match &work.execution {
            WorkExecution::Running => RunExecution::Running,
            WorkExecution::WaitingRetry {
                next_attempt,
                error,
                ..
            } => RunExecution::WaitingRetry {
                next_attempt: *next_attempt,
                retry_at: common_canister_types::DelayedTimestampMillis {
                    time: work.wake_at,
                    delay: work.wake_at.saturating_sub(now),
                },
                error: error.clone(),
            },
            WorkExecution::FinishingWithError {
                pending_requests,
                error,
            } => RunExecution::FinishingWithError {
                pending_requests: *pending_requests,
                error: error.clone(),
            },
        };
        Some(ActiveRun {
            id: self.identity.id,
            origin: self.identity.origin,
            started_at: self.identity.started_at,
            step: self.step()?,
            execution,
            load_results,
            action_results,
        })
    }

    pub fn finished_snapshot(
        &self,
        load_results: RunLoadResults,
        action_results: RunActionResults,
        processing_error: Option<LoadIssue>,
    ) -> Option<FinishedRun> {
        let finished = self.finished.as_ref()?;
        Some(FinishedRun {
            connected_count: self.counts.connected_count,
            eligible_neurons: self.counts.eligible_neurons,
            id: self.identity.id,
            origin: self.identity.origin,
            started_at: self.identity.started_at,
            finished_at: finished.finished_at,
            fallback_vote: self.fallback_vote,
            outcome: finished.outcome.clone(),
            termination_reason: finished.termination_reason,
            load_results,
            action_results,
            processing_error,
        })
    }

    pub fn load_results(&self, resolve_issue: impl Fn(u64) -> LoadIssue) -> RunLoadResults {
        let collection = |result: &LoadResult, loaded| DataLoadProgress {
            loaded,
            state: match result {
                LoadResult::NotStarted => DataLoadState::NotStarted,
                LoadResult::Loading if self.finished.is_some() => {
                    DataLoadState::Incomplete(self.interrupted_load_issue())
                }
                LoadResult::Loading => DataLoadState::Loading,
                LoadResult::Complete => DataLoadState::Complete,
                LoadResult::Incomplete { issue_id } => {
                    DataLoadState::Incomplete(resolve_issue(*issue_id))
                }
            },
        };
        let voting_power_rules = match &self.voting_power_rules {
            VotingPowerRules::NotLoaded => RulesLoadState::NotStarted,
            VotingPowerRules::Loading if self.finished.is_some() => {
                RulesLoadState::Unavailable(self.interrupted_load_issue())
            }
            VotingPowerRules::Loading => RulesLoadState::Loading,
            VotingPowerRules::NotRequired => RulesLoadState::NotRequired,
            VotingPowerRules::Loaded { .. } => RulesLoadState::Loaded,
            VotingPowerRules::Unavailable { issue_id } => {
                RulesLoadState::Unavailable(resolve_issue(*issue_id))
            }
        };
        RunLoadResults {
            neurons: collection(&self.neurons, self.counts.connected_full_neurons),
            voting_power_rules,
            proposals: collection(&self.proposals, self.counts.proposals),
        }
    }

    fn interrupted_load_issue(&self) -> LoadIssue {
        let finished = self
            .finished
            .as_ref()
            .expect("Interrupted loading belongs to a finished run");
        LoadIssue {
            time: finished.finished_at,
            message: if matches!(
                finished.termination_reason,
                Some(RunTerminationReason::Upgrade)
            ) {
                "Loading was interrupted by a canister upgrade".into()
            } else {
                "Loading did not complete before the run ended".into()
            },
            truncated: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct NeuronRecord {
    pub connect_event_id: Option<EventId>,
    pub found_in_neuron_page: bool,
    pub found_in_ballot: bool,
    pub first_seen_at: Option<TimestampMillis>,
    pub first_source_attempt: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_source: Option<EventEntryRef>,
    pub full: Option<RefreshNeuronData>,
    pub successful_vote_request: Option<u64>,
    pub permission_lost_issue: Option<u64>,
    pub refresh_decision: Option<RefreshDecision>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RefreshDecision {
    pub time: TimestampMillis,
    pub has_direct_authority: Option<bool>,
    pub outcome: RefreshDecisionOutcome,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RefreshDecisionOutcome {
    Required { request_id: u64 },
    NotRequired(RefreshSkipReason),
    NotApplicable,
    Unavailable(RefreshDataIssue),
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RefreshSkipReason {
    OutsideRefreshWindow,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RefreshDataIssue {
    MissingFullRecord,
    InvalidRefreshTimestamp,
    NoDirectAuthority,
    PermissionLost { issue_id: u64 },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RefreshNeuronData {
    pub fetched_at: TimestampMillis,
    pub source_attempt: (u64, u64),
    pub controller: Option<Principal>,
    pub canister_is_hotkey: bool,
    pub voting_power_refreshed_timestamp_seconds: Option<u64>,
}

impl NeuronRecord {
    pub fn is_refresh_candidate(&self, canister: candid::Principal, now: TimestampMillis) -> bool {
        self.permission_lost_issue.is_none()
            && self.full.as_ref().is_some_and(|full| {
                full.has_authority(canister) && full.has_valid_timestamp_at(now)
            })
    }
}

impl RefreshNeuronData {
    pub fn has_authority(&self, canister: Principal) -> bool {
        self.controller == Some(canister) || self.canister_is_hotkey
    }

    pub fn has_valid_timestamp_at(&self, now: TimestampMillis) -> bool {
        self.is_valid()
            && self
                .voting_power_refreshed_timestamp_seconds
                .is_some_and(|time| time <= now / 1000)
    }

    pub fn is_valid(&self) -> bool {
        self.voting_power_refreshed_timestamp_seconds
            .is_some_and(|time| time <= self.fetched_at / 1000)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ProposalRecord {
    pub fetched_at: TimestampMillis,
    pub source_attempt: (u64, u64),
    pub title: Option<String>,
    pub deadline_timestamp_seconds: Option<u64>,
    pub reward_status: i32,
    pub status: i32,
    pub usable: bool,
    pub has_conflict: bool,
    pub missing_deadline_issue: Option<u64>,
    pub invalid_reward_status_issue: Option<u64>,
    pub conflict_issue: Option<u64>,
    #[serde(skip)]
    pub pending_missing_deadline_issue: Option<usize>,
    #[serde(skip)]
    pub pending_invalid_reward_status_issue: Option<usize>,
    #[serde(skip)]
    pub pending_conflict_issue: Option<usize>,
}

const ACCEPT_VOTES_REWARD_STATUS: i32 = 1;
const INELIGIBLE_REWARD_STATUS: i32 = 4;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum ProposalPreference {
    Other,
    AcceptWithoutDeadline,
    AcceptWithDeadline,
}

impl ProposalRecord {
    pub fn accepts_reward_votes(&self) -> bool {
        self.reward_status == ACCEPT_VOTES_REWARD_STATUS
    }

    pub fn unresolved_issue(&self) -> Result<Option<u64>, &'static str> {
        if self.has_conflict {
            return self
                .conflict_issue
                .map(Some)
                .ok_or("Proposal conflict has no issue");
        }
        if self.deadline_timestamp_seconds.is_none() {
            return self
                .missing_deadline_issue
                .map(Some)
                .ok_or("Missing proposal deadline has no issue");
        }
        if !self.accepts_reward_votes() {
            return self
                .invalid_reward_status_issue
                .map(Some)
                .ok_or("Invalid proposal reward status has no issue");
        }
        Ok(None)
    }

    fn preference(&self) -> ProposalPreference {
        match (
            self.accepts_reward_votes(),
            self.deadline_timestamp_seconds.is_some(),
        ) {
            (true, true) => ProposalPreference::AcceptWithDeadline,
            (true, false) => ProposalPreference::AcceptWithoutDeadline,
            _ => ProposalPreference::Other,
        }
    }

    pub fn merge(self, incoming: Self) -> (Self, bool) {
        let (selected, conflict, _) = self.merge_with_selection(incoming);
        (selected, conflict)
    }

    pub fn merge_with_selection(self, incoming: Self) -> (Self, bool, bool) {
        // Unspecified and unknown reward codes do not prove a contradiction.
        let known_status =
            |status| (ACCEPT_VOTES_REWARD_STATUS..=INELIGIBLE_REWARD_STATUS).contains(&status);
        let conflicting_status = self.reward_status != incoming.reward_status
            && known_status(self.reward_status)
            && known_status(incoming.reward_status);
        let conflicting_deadline = self.deadline_timestamp_seconds.is_some()
            && incoming.deadline_timestamp_seconds.is_some()
            && self.deadline_timestamp_seconds != incoming.deadline_timestamp_seconds;
        let conflict = conflicting_status || conflicting_deadline;
        let has_conflict = self.has_conflict || incoming.has_conflict || conflict;
        let conflict_issue = self.conflict_issue.or(incoming.conflict_issue);
        let pending_conflict_issue = self
            .pending_conflict_issue
            .or(incoming.pending_conflict_issue);
        let incoming_selected = incoming.preference() > self.preference();
        let mut selected = if incoming_selected { incoming } else { self };
        selected.has_conflict = has_conflict;
        selected.conflict_issue = conflict_issue;
        selected.pending_conflict_issue = pending_conflict_issue;
        (selected, conflict, incoming_selected)
    }

    pub fn resolve_page_issues(&mut self, start: Option<u64>) {
        if let Some(index) = self.pending_missing_deadline_issue.take() {
            self.missing_deadline_issue = Some(page_issue_id(start, index));
        }
        if let Some(index) = self.pending_invalid_reward_status_issue.take() {
            self.invalid_reward_status_issue = Some(page_issue_id(start, index));
        }
        if let Some(index) = self.pending_conflict_issue.take() {
            self.conflict_issue = Some(page_issue_id(start, index));
        }
    }
}

pub fn proposal_copy_issue(
    proposal_id: u64,
    previous: &ProposalRecord,
    incoming: &ProposalRecord,
) -> Option<RunIssue> {
    let status_changed = previous.reward_status != incoming.reward_status;
    let deadline_changed = previous.deadline_timestamp_seconds.is_some()
        && incoming.deadline_timestamp_seconds.is_some()
        && previous.deadline_timestamp_seconds != incoming.deadline_timestamp_seconds;
    (status_changed || deadline_changed).then(|| RunIssue {
        time: incoming.fetched_at,
        scope: IssueScope::Proposal { proposal_id },
        source_attempt: Some(incoming.source_attempt),
        reject_code: None,
        governance_error_type: None,
        message: format!(
            "Different proposal reward status/deadline: {}/{:?} from {:?}, {}/{:?} from {:?}",
            previous.reward_status,
            previous.deadline_timestamp_seconds,
            previous.source_attempt,
            incoming.reward_status,
            incoming.deadline_timestamp_seconds,
            incoming.source_attempt,
        ),
        truncated: false,
    })
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BallotRecord {
    pub connect_event_id: Option<EventId>,
    pub fetched_at: TimestampMillis,
    pub source_attempt: (u64, u64),
    pub vote: i32,
    pub voting_power: u64,
    pub usable: bool,
    pub has_conflict: bool,
    pub unknown_vote_issue: Option<u64>,
    pub conflict_issue: Option<u64>,
    #[serde(skip)]
    pub pending_unknown_vote_issue: Option<usize>,
    #[serde(skip)]
    pub pending_conflict_issue: Option<usize>,
    pub decision: Option<BallotDecision>,
}

impl BallotRecord {
    pub fn known_vote(&self) -> Option<i32> {
        const LAST_KNOWN_VOTE: i32 = 2;
        (!self.has_conflict && (0..=LAST_KNOWN_VOTE).contains(&self.vote)).then_some(self.vote)
    }

    pub fn known_weight(&self) -> Option<u64> {
        (!self.has_conflict).then_some(self.voting_power)
    }

    pub fn is_known_zero(&self) -> bool {
        self.known_weight() == Some(0)
    }

    pub fn unresolved_issue(&self) -> Result<Option<u64>, &'static str> {
        if self.has_conflict {
            return self
                .conflict_issue
                .map(Some)
                .ok_or("Ballot conflict has no issue");
        }
        if self.known_vote().is_none() {
            return self
                .unknown_vote_issue
                .map(Some)
                .ok_or("Unknown ballot vote has no issue");
        }
        Ok(None)
    }

    pub fn merge(mut self, incoming: Self) -> (Self, bool) {
        let conflict = self.vote != incoming.vote || self.voting_power != incoming.voting_power;
        self.has_conflict |= incoming.has_conflict || conflict;
        self.conflict_issue = self.conflict_issue.or(incoming.conflict_issue);
        self.pending_conflict_issue = self
            .pending_conflict_issue
            .or(incoming.pending_conflict_issue);
        // The first raw copy remains the diagnostic representative.
        self.usable &= !self.has_conflict;
        (self, conflict)
    }

    pub fn resolve_page_issues(&mut self, start: Option<u64>) {
        if let Some(index) = self.pending_unknown_vote_issue.take() {
            self.unknown_vote_issue = Some(page_issue_id(start, index));
        }
        if let Some(index) = self.pending_conflict_issue.take() {
            self.conflict_issue = Some(page_issue_id(start, index));
        }
    }
}

fn page_issue_id(start: Option<u64>, index: usize) -> u64 {
    start
        .expect("Page issue was not saved")
        .checked_add(u64::try_from(index).expect("Page issue index overflow"))
        .expect("Page issue ID overflow")
}

pub fn ballot_copy_issue(
    proposal_id: u64,
    neuron_id: u64,
    previous: &BallotRecord,
    incoming: &BallotRecord,
) -> Option<RunIssue> {
    (previous.vote != incoming.vote || previous.voting_power != incoming.voting_power).then(|| {
        RunIssue {
            time: incoming.fetched_at,
            scope: IssueScope::Ballot {
                proposal_id,
                neuron_id,
            },
            source_attempt: Some(incoming.source_attempt),
            reject_code: None,
            governance_error_type: None,
            message: format!(
                "Conflicting ballots: vote/weight {}/{} from {:?} and {}/{} from {:?}",
                previous.vote,
                previous.voting_power,
                previous.source_attempt,
                incoming.vote,
                incoming.voting_power,
                incoming.source_attempt
            ),
            truncated: false,
        }
    })
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BallotDecision {
    pub time: TimestampMillis,
    pub outcome: VoteDecision,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum VoteDecision {
    Required { request_id: u64 },
    NotRequired(VoteSkipReason),
    Unavailable(VoteDataIssue),
}

#[derive(Serialize, Deserialize, Clone)]
pub enum VoteSkipReason {
    AlreadyVoted,
    ZeroVotingPower,
    DeadlinePassed,
    OutsideFallbackWindow,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum VoteDataIssue {
    MissingProposal,
    InvalidProposal,
}

// Known deadlines precede missing deadlines; both groups use the same ID tie-breakers.
pub type ActionPriority = (u8, u64, (u64, u64));

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionPart {
    Voting,
    Refresh,
}

impl ActionPart {
    pub fn matches_position(self, position: &RunPosition) -> bool {
        matches!(
            (self, position),
            (Self::Voting, RunPosition::CastFallbackVotes)
                | (Self::Refresh, RunPosition::RefreshVotingPower)
        )
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RequestKind {
    NeuronPage {
        page_number: u64,
        page_size: u64,
    },
    VotingPowerRules,
    ProposalPage {
        before_proposal: Option<u64>,
        page_size: u64,
    },
    RegisterVote {
        neuron_id: u64,
        proposal_id: u64,
        vote: FallbackVote,
        deadline_timestamp_seconds: Option<u64>,
    },
    RefreshVotingPower {
        neuron_id: u64,
    },
}

impl RequestKind {
    pub(super) fn from_read_parameters(parameters: &ReadRequestParameters) -> Self {
        match parameters {
            ReadRequestParameters::NeuronPage(page) => Self::NeuronPage {
                page_number: page.page_number.expect("Read page number is missing"),
                page_size: page.page_size.expect("Read page size is missing"),
            },
            ReadRequestParameters::VotingPowerRules => Self::VotingPowerRules,
            ReadRequestParameters::ProposalPage(page) => Self::ProposalPage {
                before_proposal: page.before_proposal,
                page_size: page.page_size,
            },
        }
    }

    pub fn vote_deadline_passed(&self, now: TimestampMillis) -> bool {
        matches!(self, Self::RegisterVote { deadline_timestamp_seconds: Some(deadline), .. }
            if u128::from(*deadline) * 1000 <= u128::from(now))
    }

    pub fn action(&self) -> Option<(ActionPart, u64)> {
        match self {
            Self::RegisterVote { neuron_id, .. } => Some((ActionPart::Voting, *neuron_id)),
            Self::RefreshVotingPower { neuron_id } => Some((ActionPart::Refresh, *neuron_id)),
            _ => None,
        }
    }

    pub fn action_priority(&self) -> Option<ActionPriority> {
        match self {
            Self::RegisterVote {
                neuron_id,
                proposal_id,
                deadline_timestamp_seconds,
                ..
            } => Some(match deadline_timestamp_seconds {
                Some(deadline) => (0, *deadline, (*proposal_id, *neuron_id)),
                None => (1, 0, (*proposal_id, *neuron_id)),
            }),
            Self::RefreshVotingPower { neuron_id } => Some((0, 0, (0, *neuron_id))),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RequestRecord {
    pub created_at: TimestampMillis,
    pub kind: RequestKind,
    pub state: RequestState,
    pub last_issue: Option<u64>,
    pub uncertain_effect: Option<u64>,
    pub events: RequestEventRefs,
}

impl RequestRecord {
    pub(super) fn read_preparation(
        &self,
        run_id: RunId,
        request_id: u64,
    ) -> Result<&ReadPreparation, &'static str> {
        let origin = self
            .events
            .origin
            .ok_or("Read preparation reference is missing")?;
        let RequestOrigin::ReadRequest { event_id } = origin else {
            return Err("Action used as a read request");
        };
        let prepared = self
            .events
            .read_preparation
            .as_ref()
            .ok_or("Prepared read parameters are missing")?;
        if prepared.run_id != run_id {
            return Err("Read origin belongs to another run");
        }
        if prepared.request_id != request_id {
            return Err("Read origin belongs to another request");
        }
        if prepared.event_id != event_id {
            return Err("Read origin does not match its preparation");
        }
        if RequestKind::from_read_parameters(&prepared.parameters) != self.kind {
            return Err("Read parameters changed after preparation");
        }
        Ok(prepared)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ReadPreparation {
    pub run_id: RunId,
    pub request_id: u64,
    pub event_id: EventId,
    pub parameters: ReadRequestParameters,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum AttemptEventKind {
    Started,
    Finished,
    NotSent,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct AttemptEventRef {
    pub id: EventId,
    pub attempt: u64,
    pub kind: AttemptEventKind,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct RequestEventRefs {
    pub origin: Option<RequestOrigin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_preparation: Option<ReadPreparation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt: Option<AttemptEventRef>,
    pub uncertain_effect_event_id: Option<EventId>,
    pub page: Option<InputPageProgress>,
}

impl RequestEventRefs {
    pub fn last_attempt_event_id(&self) -> Option<EventId> {
        self.last_attempt.map(|event| event.id)
    }

    pub(super) fn attempt_event_id(&self, attempt: u64, kind: AttemptEventKind) -> Option<EventId> {
        self.last_attempt
            .filter(|event| event.attempt == attempt && event.kind == kind)
            .map(|event| event.id)
    }
}

#[derive(Clone, Copy)]
pub enum RequestFailureKind {
    InvalidRequest,
    SendFailed,
    InsufficientCycles,
    Rejected,
    Unknown,
    DecodeFailed,
    ResponseTooLarge,
}

impl RequestFailureKind {
    pub fn attempt_outcome(self, issue_id: u64) -> AttemptOutcome {
        match self {
            Self::InvalidRequest | Self::SendFailed | Self::InsufficientCycles => {
                AttemptOutcome::SendFailed { issue_id }
            }
            Self::Rejected => AttemptOutcome::Rejected { issue_id },
            Self::Unknown => AttemptOutcome::Unknown { issue_id },
            Self::DecodeFailed => AttemptOutcome::DecodeFailed { issue_id },
            Self::ResponseTooLarge => AttemptOutcome::ResponseTooLarge { issue_id },
        }
    }
}

pub struct ReadAttemptFailure {
    pub kind: RequestFailureKind,
    pub issue: RunIssue,
    pub sent: bool,
    pub retry_at: Option<TimestampMillis>,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RequestState {
    Prepared,
    AwaitingReply {
        attempt: u64,
    },
    WaitingRetry {
        next_attempt: u64,
        retry_at: TimestampMillis,
    },
    Finished {
        finished_at: TimestampMillis,
        outcome: RequestOutcome,
    },
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RequestOutcome {
    Succeeded,
    Skipped { reason: RequestSkipReason },
    Failed { issue_id: u64 },
    Unknown { issue_id: u64 },
}

#[derive(Serialize, Deserialize, Clone)]
pub enum RequestSkipReason {
    AlreadyVoted,
    PermissionLost,
}

pub enum ActionDisposition {
    Succeeded,
    Skipped(RequestSkipReason),
    Failed,
    Retry { retry_at: TimestampMillis },
}

pub struct ActionAttemptResult {
    pub sent: bool,
    pub outcome: AttemptOutcome,
    pub effect_unknown: bool,
    pub issue_id: Option<u64>,
    pub disposition: ActionDisposition,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum AttemptRecord {
    Prepared {
        prepared_at: TimestampMillis,
    },
    AwaitingReply {
        prepared_at: TimestampMillis,
        sent_at: TimestampMillis,
    },
    Finished {
        prepared_at: TimestampMillis,
        sent_at: Option<TimestampMillis>,
        finished_at: TimestampMillis,
        outcome: AttemptOutcome,
        effect_unknown: bool,
    },
}

#[derive(Serialize, Deserialize, Clone)]
pub enum AttemptOutcome {
    NotSent,
    Succeeded,
    SendFailed { issue_id: u64 },
    Rejected { issue_id: u64 },
    DecodeFailed { issue_id: u64 },
    ResponseTooLarge { issue_id: u64 },
    GovernanceError { issue_id: u64 },
    Unknown { issue_id: u64 },
}

#[derive(Serialize, Deserialize, Clone)]
pub enum IssueScope {
    Processor,
    Neuron {
        neuron_id: u64,
    },
    NeuronInput {
        neuron_id: u64,
        problem: NeuronInputProblem,
    },
    Proposal {
        proposal_id: u64,
    },
    Ballot {
        proposal_id: u64,
        neuron_id: u64,
    },
    Request {
        request_id: u64,
        attempt: Option<u64>,
    },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RunIssue {
    pub time: TimestampMillis,
    pub scope: IssueScope,
    pub source_attempt: Option<(u64, u64)>,
    pub reject_code: Option<u32>,
    pub governance_error_type: Option<i32>,
    pub message: String,
    pub truncated: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct StoredIssue {
    pub data: RunIssue,
    pub event_id: Option<EventId>,
}

impl std::ops::Deref for StoredIssue {
    type Target = RunIssue;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl RunIssue {
    pub fn stored_size(&self) -> usize {
        // Size bound only: no future event ID is assigned or persisted here.
        CBor(StoredIssue {
            data: self.clone(),
            event_id: Some(u64::MAX),
        })
        .to_bytes()
        .len()
    }

    pub fn limit_message(&mut self, max_bytes: usize) {
        self.truncated |= truncate_utf8(&mut self.message, max_bytes);
    }
}
