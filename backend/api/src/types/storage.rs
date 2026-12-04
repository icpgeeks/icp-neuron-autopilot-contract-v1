use candid::{CandidType, Principal};
use common_canister_types::{DelayedTimestampMillis, TimestampMillis};
use serde::{Deserialize, Serialize};

pub type RunId = u64;

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct StorageInformation {
    pub state: ActivatedStorage,
    /// Number of persisted model events; not a storage schema version.
    pub update_version: u64,
    pub canister_cycles_state: CanisterCyclesState,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ActivatedStorage {
    pub owner: Principal,
    pub connected_count: u64,
    pub blocked_count: u64,
    pub activation_time: TimestampMillis,
    pub config: StorageConfig,
    pub schedule: AutomaticSchedule,
    pub run: Option<ActiveRun>,
    pub last_run: Option<FinishedRun>,
    pub run_statistics: RunStatistics,
    pub schedule_processing: Option<DelayedTimestampMillis>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct RunStatistics {
    pub completed: u64,
    pub partial: u64,
    pub failed: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct StorageConfig {
    pub fallback_vote: FallbackVote,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum FallbackVote {
    Yes,
    No,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct AutomaticSchedule {
    pub next_run_time: TimestampMillis,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct RunIdentity {
    pub id: RunId,
    pub origin: RunOrigin,
    pub started_at: TimestampMillis,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunOrigin {
    Manual,
    Timer,
}

// Candid records are flat: the shared RunIdentity fields are repeated explicitly.
#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ActiveRun {
    pub id: RunId,
    pub origin: RunOrigin,
    pub started_at: TimestampMillis,
    pub step: RunStep,
    pub execution: RunExecution,
    pub load_results: RunLoadResults,
    pub action_results: RunActionResults,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct RunActionResults {
    pub voting: ActionResultSummary,
    pub refresh: ActionResultSummary,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ActionResultSummary {
    pub state: RunPartState,
    pub progress: ActionProgress,
    pub not_required: u64,
    pub not_applicable: u64,
    pub unavailable: u64,
    pub failed: u64,
    pub unknown: u64,
    pub not_completed: u64,
    pub no_actions_required: bool,
    pub issue: Option<LoadIssue>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RunPartState {
    NotStarted,
    Preparing,
    Running,
    Finished(RunPartOutcome),
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunPartOutcome {
    Success,
    PartialSuccess,
    Failed,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct RunLoadResults {
    pub neurons: DataLoadProgress,
    pub voting_power_rules: RulesLoadState,
    pub proposals: DataLoadProgress,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct DataLoadProgress {
    pub loaded: u64,
    pub state: DataLoadState,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum DataLoadState {
    NotStarted,
    Loading,
    Complete,
    Incomplete(LoadIssue),
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RulesLoadState {
    NotStarted,
    Loading,
    NotRequired,
    Loaded,
    Unavailable(LoadIssue),
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct LoadIssue {
    pub time: TimestampMillis,
    pub message: String,
    pub truncated: bool,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RunExecution {
    Running,
    /// Only delayed retries remain; concurrent ready/running requests use Running.
    WaitingRetry {
        next_attempt: u64,
        retry_at: DelayedTimestampMillis,
        error: ProcessingError,
    },
    FinishingWithError {
        pending_requests: u64,
        error: ProcessingError,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RunStep {
    FindNeurons { loaded: u64 },
    LoadVotingPowerRules,
    FindProposals { loaded: u64 },
    PrepareActions,
    CastFallbackVotes(ActionProgress),
    ConfirmFollowing(Option<ActionProgress>),
    SaveReport,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ActionProgress {
    pub total: u64,
    pub processed: u64,
    pub succeeded: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct FinishedRun {
    pub connected_count: u64,
    pub eligible_neurons: u64,
    pub id: RunId,
    pub origin: RunOrigin,
    pub started_at: TimestampMillis,
    pub finished_at: TimestampMillis,
    pub fallback_vote: FallbackVote,
    pub outcome: RunOutcome,
    pub termination_reason: Option<RunTerminationReason>,
    pub load_results: RunLoadResults,
    pub action_results: RunActionResults,
    pub processing_error: Option<LoadIssue>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RunOutcome {
    Success,
    PartialSuccess,
    Failed(ProcessingError),
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunTerminationReason {
    Upgrade,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ProcessingError {
    pub time: TimestampMillis,
    pub message: String,
}

#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct CanisterCyclesState {
    pub initial_cycles: u128,
    pub warning_threshold_cycles: u128,
    pub critical_threshold_cycles: u128,
    pub current_cycles: u128,
}
