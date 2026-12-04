use candid::{CandidType, Principal};
use serde::{Deserialize, Serialize};

use super::storage::FallbackVote;

pub type EventId = u64;

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct CycleBalanceSample {
    pub time: u64,
    pub balance: u128,
}

// An absent reference is Option::None; ID 0 and entry index 0 are valid addresses.
#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct EventEntryRef {
    pub event_id: EventId,
    pub entry_index: u64,
}

// The role determines whether preparation is a whole event or one grouped decision.
#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RequestOrigin {
    ReadRequest {
        event_id: EventId,
    },
    VoteDecision {
        entry: EventEntryRef,
        connect_event_id: EventId,
    },
    RefreshDecision {
        entry: EventEntryRef,
        connect_event_id: EventId,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct RunParameters {
    pub contract_version: String,
    pub governance_canister_id: Principal,
    pub fallback_vote: FallbackVote,
    pub fallback_window_millis: u64,
    pub refresh_window_permyriad: u64,
    pub neurons_page_size: u64,
    pub proposals_page_size: u64,
    pub governance_timeout_seconds: u32,
    pub governance_retry_delays_millis: Vec<u64>,
    pub action_concurrency: u64,
    pub action_poll_max_records: u64,
    pub action_poll_max_bytes: u64,
    pub processing_batch_max_records: u64,
    pub processing_batch_max_bytes: u64,
    pub processing_batch_metadata_max_bytes: u64,
    pub governance_response_max_bytes: u64,
    pub governance_decoding_quota: u64,
    pub governance_skipping_quota: u64,
    pub error_message_max_bytes: u64,
    pub processing_step_delay_millis: u64,
    pub processing_health_delay_millis: u64,
    pub adaptive_schedule: AdaptiveScheduleParameters,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct AdaptiveScheduleParameters {
    pub first_delay_millis: u64,
    pub deadline_lead_millis: u64,
    pub search_delay_millis: u64,
    pub backup_delay_millis: u64,
    pub retry_delay_millis: u64,
    pub connect_delay_millis: u64,
    pub appointment: Option<ScheduleAppointment>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleRole {
    Ordinary,
    Backup,
    Retry,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleReason {
    Search,
    Deadline,
    Connected,
    Retry,
    IncompleteWork,
    LostDelivery,
    Busy,
    Upgrade,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ScheduleAppointment {
    pub role: ScheduleRole,
    pub generation: u64,
    pub previous_generation: Option<u64>,
    pub scheduled_time: u64,
    pub main_time: Option<u64>,
    pub reasons: Vec<ScheduleReason>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleTransitionKind {
    Assigned,
    Waiting,
    Started,
    Skipped,
    Cancelled,
    Recovered,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ScheduleTransition {
    pub kind: ScheduleTransitionKind,
    pub appointments: Vec<ScheduleAppointment>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct RunPartTotals {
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
    pub no_actions_required: bool,
}

// Error text belongs to its cause event, not to each state transition.
#[derive(CandidType, Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum RunMode {
    Running,
    WaitingRetry { request_id: u64, next_attempt: u64 },
    FinishingWithError { pending_requests: u64 },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronSubaccountParameter {
    pub subaccount: Vec<u8>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronPageParameters {
    pub page_size: Option<u64>,
    pub include_public_neurons_in_full_neurons: Option<bool>,
    pub neuron_ids: Vec<u64>,
    pub page_number: Option<u64>,
    pub include_empty_neurons_readable_by_caller: Option<bool>,
    pub neuron_subaccounts: Option<Vec<NeuronSubaccountParameter>>,
    pub include_neurons_readable_by_caller: bool,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ProposalPageParameters {
    pub before_proposal: Option<u64>,
    pub page_size: u64,
    pub include_reward_status: Vec<i32>,
    pub omit_large_fields: Option<bool>,
    pub exclude_topic: Vec<i32>,
    pub include_all_manage_neuron_proposals: Option<bool>,
    pub include_status: Vec<i32>,
    pub return_self_describing_action: Option<bool>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ReadRequestParameters {
    NeuronPage(NeuronPageParameters),
    VotingPowerRules,
    ProposalPage(ProposalPageParameters),
}

impl ReadRequestParameters {
    pub fn method(&self) -> &'static str {
        match self {
            Self::NeuronPage(_) => "list_neurons",
            Self::VotingPowerRules => "get_network_economics_parameters",
            Self::ProposalPage(_) => "list_proposals",
        }
    }
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct RetryScheduled {
    pub reason_issue_id: u64,
    pub next_attempt: u64,
    pub prepared_at: u64,
    pub delay_millis: u64,
    pub retry_at: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunEventOutcome {
    Success,
    PartialSuccess,
    Failed,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronObservation {
    pub position: u64,
    pub neuron_id: Option<u64>,
    pub full: Option<NeuronRefreshObservation>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronRefreshObservation {
    pub controller: Option<Principal>,
    pub canister_is_hotkey: bool,
    pub voting_power_refreshed_timestamp_seconds: Option<u64>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct InputPageProgress {
    pub request_id: u64,
    pub attempt: u64,
    pub response_event_id: EventId,
    pub last_observation_event_id: Option<EventId>,
    pub last_applied_event_id: Option<EventId>,
    pub observed: u64,
    pub applied: u64,
    pub total_observations: u64,
    pub total_rows: u64,
    pub complete: bool,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum InputCursor {
    Neurons(super::neuron::NeuronPageCursor),
    Proposals {
        before_proposal: Option<u64>,
        page_size: u64,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum InputLoadOutcome {
    Complete,
    Incomplete { issue_event_id: EventId },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum RulesResolution {
    NotRequired,
    Loaded {
        start_reducing_after_seconds: u64,
        response_event_id: EventId,
    },
    Unavailable {
        issue_event_id: EventId,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum PageRowEffect {
    Neuron {
        neuron_id: u64,
        observed: EventEntryRef,
        selected_full: Option<EventEntryRef>,
        inserted: bool,
        detection_changed: bool,
        full_changed: bool,
    },
    Issue {
        issue_event_id: EventId,
    },
    ObservationIssue {
        issue_event_id: EventId,
        sources: Vec<EventEntryRef>,
    },
    Proposal {
        proposal_id: u64,
        copy: CopyApplication,
    },
    Ballot {
        proposal_id: u64,
        neuron_id: u64,
        copy: CopyApplication,
        connect_event_id: Option<EventId>,
        neuron_inserted: bool,
        neuron_detection_changed: bool,
    },
    NeuronFromBallot {
        neuron_id: u64,
        observed: EventEntryRef,
        inserted: bool,
        detection_changed: bool,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ProposalObservation {
    pub ballot_count: u64,
    pub position: u64,
    pub proposal_id: Option<u64>,
    pub title: Option<String>,
    pub title_omitted_for_size: bool,
    pub deadline_timestamp_seconds: Option<u64>,
    pub reward_status: i32,
    pub status: i32,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ProposalPageObservation {
    Proposal(ProposalObservation),
    Ballot {
        proposal: ProposalObservationParent,
        position: u64,
        neuron_id: u64,
        vote: i32,
        voting_power: u64,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum ProposalObservationParent {
    EarlierEvent(EventEntryRef),
    EarlierEntry(u64),
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct CopyApplication {
    pub observed: EventEntryRef,
    pub previous: Option<EventEntryRef>,
    pub selected: Option<EventEntryRef>,
    pub inserted: bool,
    pub changed: bool,
    pub has_conflict: bool,
    pub issue_event_id: Option<EventId>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct VoteDecisionEntry {
    pub proposal_id: u64,
    pub neuron_id: u64,
    pub connect_event_id: EventId,
    pub proposal_source: Option<EventEntryRef>,
    pub ballot_source: Option<EventEntryRef>,
    pub reward_status: Option<i32>,
    pub deadline_timestamp_seconds: Option<u64>,
    pub known_vote: Option<i32>,
    pub known_weight: Option<u64>,
    pub ballot_conflict: bool,
    pub proposal_conflict: bool,
    pub proposal_conflict_issue_event_id: Option<EventId>,
    pub issue_event_id: Option<EventId>,
    pub fallback: FallbackVote,
    pub fallback_window_millis: u64,
    pub decided_at: u64,
    pub outcome: VoteDecisionFact,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum VoteDecisionFact {
    RegisterVote { request_id: u64, attempt: u64 },
    AlreadyVoted,
    ZeroVotingPower,
    DeadlinePassed,
    OutsideFallbackWindow,
    MissingProposal,
    InvalidProposal,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct RefreshDecisionEntry {
    pub neuron_id: u64,
    pub connect_event_id: EventId,
    pub neuron_source: Option<EventEntryRef>,
    pub neuron_discovery_source: Option<EventEntryRef>,
    pub rules_event_id: Option<EventId>,
    pub issue_event_id: Option<EventId>,
    pub found_in_neuron_page: bool,
    pub found_in_ballot: bool,
    pub refreshed_at_seconds: Option<u64>,
    pub has_direct_authority: Option<bool>,
    pub start_reducing_after_seconds: Option<u64>,
    pub refresh_window_permyriad: u64,
    pub allowed_remaining: Option<RefreshThreshold>,
    pub decided_at: u64,
    pub outcome: RefreshDecisionFact,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct RefreshThreshold {
    pub seconds: u64,
    pub millis: u16,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum RefreshDecisionFact {
    RefreshVotingPower { request_id: u64, attempt: u64 },
    OutsideRefreshWindow,
    NotApplicable,
    MissingFullRecord,
    InvalidRefreshTimestamp,
    NoDirectAuthority,
    PermissionLost,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum UnsentActionReason {
    DeadlinePassed {
        deadline_timestamp_seconds: u64,
        checked_at: u64,
    },
    PermissionLost {
        cause_event_id: EventId,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct PendingRunAttempt {
    pub request_id: u64,
    pub attempt: u64,
    pub last_event_id: Option<EventId>,
    pub request_origin: Option<RequestOrigin>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum IgnoredReplyReason {
    RunClosed,
    StepChanged,
    AttemptChanged,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum InputPosition {
    Neurons {
        cursor: super::neuron::NeuronPageCursor,
        applied: u64,
    },
    Proposals {
        before: Option<u64>,
        page_size: u64,
        classified: u64,
        applied: u64,
        final_check: Option<ProposalFinalCheck>,
    },
    Rules {
        after_neuron: Option<u64>,
    },
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum ProposalFinalCheck {
    Proposals { after: Option<u64> },
    Ballots { after: Option<(u64, u64)> },
}
