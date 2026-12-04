use candid::{CandidType, Principal};
use serde::{Deserialize, Serialize};

use super::storage::{FallbackVote, FinishedRun, RunStep};

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ReportSource {
    pub request_id: u64,
    pub attempt: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ReportCounts {
    pub connected_count: u64,
    pub eligible_neurons: u64,
    pub neurons: u64,
    pub full_neurons: u64,
    pub invalid_full_neurons: u64,
    pub proposals: u64,
    pub ballots: u64,
    pub requests: u64,
    pub attempts: u64,
    pub issues: u64,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportVotingPowerRules {
    NotLoaded,
    NotRequired,
    Loaded {
        fetched_at: u64,
        source: ReportSource,
        start_reducing_after_seconds: u64,
    },
    Unavailable {
        issue_id: u64,
    },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct RunReportSummary {
    pub run: FinishedRun,
    pub last_step: RunStep,
    pub fallback_window_millis: u64,
    pub refresh_window_permyriad: u64,
    pub voting_power_rules: ReportVotingPowerRules,
    pub voting_preparation_complete: bool,
    pub refresh_preparation_complete: bool,
    pub counts: ReportCounts,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportSkipReason {
    AlreadyVoted,
    ZeroVotingPower,
    DeadlinePassed,
    OutsideFallbackWindow,
    OutsideRefreshWindow,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportUnavailableReason {
    MissingProposal,
    InvalidProposal,
    MissingFullRecord,
    InvalidRefreshTimestamp,
    NoDirectAuthority,
    PermissionLost { issue_id: u64 },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportDecision {
    NotChecked,
    Required {
        time: u64,
        request_id: u64,
    },
    NotRequired {
        time: u64,
        reason: ReportSkipReason,
    },
    NotApplicable {
        time: u64,
    },
    Unavailable {
        time: u64,
        reason: ReportUnavailableReason,
    },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportNeuronData {
    pub fetched_at: u64,
    pub source: ReportSource,
    pub controller: Option<Principal>,
    pub canister_is_hotkey: bool,
    pub voting_power_refreshed_timestamp_seconds: Option<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportNeuron {
    pub id: u64,
    pub found_in_neuron_page: bool,
    pub found_in_ballot: bool,
    pub first_seen_at: Option<u64>,
    pub first_source: Option<ReportSource>,
    pub full: Option<ReportNeuronData>,
    pub successful_vote_request: Option<u64>,
    pub permission_lost_issue: Option<u64>,
    pub has_direct_authority: Option<bool>,
    pub refresh_decision: ReportDecision,
    pub action_result: Option<ReportActionResult>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportProposal {
    pub id: u64,
    pub fetched_at: u64,
    pub source: ReportSource,
    pub title: Option<String>,
    pub deadline_timestamp_seconds: Option<u64>,
    pub reward_status: i32,
    pub status: i32,
    pub usable: bool,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportBallot {
    pub proposal_id: u64,
    pub neuron_id: u64,
    pub fetched_at: u64,
    pub source: ReportSource,
    pub vote: i32,
    pub voting_power: u64,
    pub usable: bool,
    pub has_conflict: bool,
    pub known_vote: Option<i32>,
    pub known_voting_power: Option<u64>,
    pub decision: ReportDecision,
    pub action_result: Option<ReportActionResult>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportActionResult {
    pub request_id: u64,
    pub outcome: ReportRequestOutcome,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportRequestKind {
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

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportRequestPhase {
    Prepared,
    AwaitingReply { attempt: u64 },
    WaitingRetry { next_attempt: u64, retry_at: u64 },
    Finished { finished_at: u64 },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ReportRequestSkipReason {
    AlreadyVoted,
    PermissionLost,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ReportRequestOutcome {
    NotCompleted,
    Succeeded,
    Skipped { reason: ReportRequestSkipReason },
    Failed { issue_id: u64 },
    Unknown { issue_id: Option<u64> },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportRequest {
    pub id: u64,
    pub created_at: u64,
    pub kind: ReportRequestKind,
    pub phase: ReportRequestPhase,
    pub outcome: ReportRequestOutcome,
    pub last_issue: Option<u64>,
    pub uncertain_effect: Option<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportAttemptPhase {
    Prepared,
    AwaitingReply,
    Finished,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ReportAttemptOutcome {
    NotSent,
    ReplyNotReceived,
    Succeeded,
    SendFailed { issue_id: u64 },
    Rejected { issue_id: u64 },
    DecodeFailed { issue_id: u64 },
    ResponseTooLarge { issue_id: u64 },
    GovernanceError { issue_id: u64 },
    Unknown { issue_id: u64 },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReportAttempt {
    pub request_id: u64,
    pub attempt: u64,
    pub phase: ReportAttemptPhase,
    pub prepared_at: u64,
    pub sent_at: Option<u64>,
    pub finished_at: Option<u64>,
    pub outcome: ReportAttemptOutcome,
    pub effect_unknown: bool,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ReportIssueScope {
    Processor,
    Neuron {
        neuron_id: u64,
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

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ReportIssue {
    pub id: u64,
    pub time: u64,
    pub scope: ReportIssueScope,
    pub source: Option<ReportSource>,
    pub reject_code: Option<u32>,
    pub governance_error_type: Option<i32>,
    pub message: String,
    pub truncated: bool,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum RunReportRecord {
    Neuron(ReportNeuron),
    Proposal(ReportProposal),
    Ballot(ReportBallot),
    Request(ReportRequest),
    Attempt(ReportAttempt),
    Issue(ReportIssue),
}

#[derive(CandidType, Deserialize, Debug)]
pub enum ReportReadError {
    NotActivated,
    NotOwner,
    RunNotFound,
    RunEvicted,
    ReportNotFinished,
    RecordNotFound,
    InvalidPage { max_count: u64 },
}

impl From<crate::get_storage_information_query::GetStorageInformationError> for ReportReadError {
    fn from(error: crate::get_storage_information_query::GetStorageInformationError) -> Self {
        match error {
            crate::get_storage_information_query::GetStorageInformationError::NotActivated => {
                Self::NotActivated
            }
            crate::get_storage_information_query::GetStorageInformationError::NotOwner => {
                Self::NotOwner
            }
        }
    }
}

#[derive(CandidType, Deserialize, Debug)]
pub enum ReportResponse<T> {
    Ok(T),
    Err(ReportReadError),
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportCollection {
    Neurons,
    Following,
    Proposals,
    Requests,
    Issues,
    Ballots { proposal_id: u64 },
    Attempts { request_id: u64 },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub enum ReportRecordKey {
    Neuron { neuron_id: u64 },
    Proposal { proposal_id: u64 },
    Ballot { proposal_id: u64, neuron_id: u64 },
    Request { request_id: u64 },
    Attempt { request_id: u64, attempt: u64 },
    Issue { issue_id: u64 },
}

#[derive(CandidType, Deserialize, Debug)]
pub struct ReportPage {
    pub records: Vec<RunReportRecord>,
    pub total_count: u64,
}
