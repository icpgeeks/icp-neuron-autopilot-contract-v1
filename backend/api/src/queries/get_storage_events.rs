use candid::{CandidType, Principal};
use common_canister_types::{SortingOrder, TimestampMillis};
use serde::{Deserialize, Serialize};

use crate::get_storage_information_query::GetStorageInformationError;
use crate::types::events::CycleBalanceSample;
use crate::types::events::{
    EventId, IgnoredReplyReason, InputCursor, InputLoadOutcome,
    InputPageProgress, InputPosition, NeuronObservation, PageRowEffect, PendingRunAttempt,
    ProposalPageObservation, ReadRequestParameters, RefreshDecisionEntry, RequestOrigin,
    RetryScheduled, RulesResolution, RunEventOutcome, RunMode, RunParameters, RunPartTotals,
    UnsentActionReason, VoteDecisionEntry,
};
use crate::types::neuron_selection::NeuronSelectionAction;
use crate::types::report::{ReportAttemptOutcome, ReportCounts, ReportIssue, ReportRequestOutcome};
use crate::types::storage::{FallbackVote, RunId, RunOrigin, RunStep, RunTerminationReason};

pub type Args = GetStorageEventsArgs;
pub type Response = GetStorageEventsResponse;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetStorageEventsArgs {
    pub start: u64,
    pub count: u64,
    pub order: Option<SortingOrder>,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum GetStorageEventsResponse {
    Ok(GetStorageEventsResult),
    Err(GetStorageInformationError),
}

#[derive(CandidType, Deserialize, Debug)]
pub struct GetStorageEventsResult {
    pub total_count: u64,
    pub events: Vec<IdentifiedStorageEvent>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct IdentifiedStorageEvent {
    pub id: EventId,
    pub time: TimestampMillis,
    pub event: StorageEvent,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum StorageEvent {
    Initialized {
        initial_cycles: u128,
    },
    InstallationMemoryRecorded {
        heap_bytes: u64,
        stable_memory_bytes: u64,
    },
    ContractUpgraded {
        version: String,
    },
    ContractActivated {
        owner: Principal,
        fallback_vote: FallbackVote,
        next_run_time: TimestampMillis,
    },
    NeuronSelectionChanged {
        neuron_id: u64,
        action: NeuronSelectionAction,
    },
    FallbackVoteChanged {
        previous_fallback_vote: FallbackVote,
        fallback_vote: FallbackVote,
    },
    CyclesShortage {
        operation: String,
        run_id: Option<RunId>,
        request_id: Option<u64>,
        cause_event_id: Option<EventId>,
    },
    AutomaticRunProcessed {
        scheduled_time: TimestampMillis,
        next_run_time: TimestampMillis,
        run_id: Option<RunId>,
        run_started_event_id: Option<EventId>,
        schedule_transition: crate::types::events::ScheduleTransition,
    },
    #[serde(deserialize_with = "decode_run_started")]
    RunStarted {
        run_id: RunId,
        origin: RunOrigin,
        scheduled_time: Option<TimestampMillis>,
        connected_count: u64,
        parameters: RunParameters,
        heap_bytes: u64,
        stable_memory_bytes: u64,
    },
    RunStateChanged {
        run_id: RunId,
        revision: u64,
        step: RunStep,
        mode: RunMode,
    },
    CheckpointSaved {
        run_id: RunId,
        revision: u64,
        wake_at: TimestampMillis,
        step: RunStep,
    },
    #[serde(deserialize_with = "decode_request_prepared")]
    RequestPrepared {
        run_id: RunId,
        request_id: u64,
        method: String,
        parameters: ReadRequestParameters,
        attempt: u64,
        prepared_at: TimestampMillis,
    },
    AttemptStarted {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        request_origin: RequestOrigin,
        previous_attempt_event_id: Option<EventId>,
    },
    #[serde(deserialize_with = "decode_attempt_finished")]
    AttemptFinished {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        started_event_id: EventId,
        sent: bool,
        effect_unknown: bool,
        outcome: ReportAttemptOutcome,
        request_outcome: ReportRequestOutcome,
        error: Option<ReportIssue>,
        retry: Option<RetryScheduled>,
    },
    AttemptNotSent {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        request_origin: RequestOrigin,
        previous_attempt_event_id: Option<EventId>,
        uncertain_effect_event_id: Option<EventId>,
        reason: UnsentActionReason,
        request_outcome: ReportRequestOutcome,
        error: Option<ReportIssue>,
    },
    RunIssueRecorded {
        run_id: RunId,
        issue: ReportIssue,
        source_event_id: Option<EventId>,
    },
    NeuronsObserved {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        response_event_id: EventId,
        fetched_at: TimestampMillis,
        previous_event_id: Option<EventId>,
        entries: Vec<NeuronObservation>,
    },
    #[serde(deserialize_with = "decode_proposals_observed")]
    ProposalsObserved {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        response_event_id: EventId,
        fetched_at: TimestampMillis,
        previous_event_id: Option<EventId>,
        start: u64,
        entries: Vec<ProposalPageObservation>,
    },
    PageRowsApplied {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        response_event_id: EventId,
        previous_event_id: Option<EventId>,
        start: u64,
        rows: Vec<PageRowEffect>,
    },
    PageApplied {
        run_id: RunId,
        progress: InputPageProgress,
        next_cursor: Option<InputCursor>,
        incomplete_issue_event_id: Option<EventId>,
    },
    InputLoadFinished {
        run_id: RunId,
        step: RunStep,
        outcome: InputLoadOutcome,
        counts: ReportCounts,
    },
    RulesResolved {
        run_id: RunId,
        resolution: RulesResolution,
    },
    VoteDecisionsPrepared {
        run_id: RunId,
        entries: Vec<VoteDecisionEntry>,
    },
    RefreshDecisionsPrepared {
        run_id: RunId,
        entries: Vec<RefreshDecisionEntry>,
    },
    InputPositionSaved {
        run_id: RunId,
        position: InputPosition,
        request: Option<PendingRunAttempt>,
    },
    InputPageReceived {
        run_id: RunId,
        progress: InputPageProgress,
        total_pages_available: Option<u64>,
    },
    ActionRetriesReady {
        run_id: RunId,
        requests: Vec<PendingRunAttempt>,
    },
    ReplyIgnored {
        run_id: RunId,
        request_id: u64,
        attempt: u64,
        attempt_event_id: Option<EventId>,
        reason: IgnoredReplyReason,
    },
    #[serde(deserialize_with = "decode_run_finished")]
    RunFinished {
        run_id: RunId,
        run_started_event_id: EventId,
        revision: u64,
        outcome: RunEventOutcome,
        termination_reason: Option<RunTerminationReason>,
        issue_event_id: Option<EventId>,
        last_step: RunStep,
        unfinished_page: Option<InputPageProgress>,
        pending_attempts: Option<Vec<PendingRunAttempt>>,
        counts: ReportCounts,
        voting: RunPartTotals,
        refresh: RunPartTotals,
        heap_bytes: u64,
        stable_memory_bytes: u64,
    },
    RunCycleBalancesRecorded {
        run_id: RunId,
        run_finished_event_id: EventId,
        start_sample: Option<CycleBalanceSample>,
        finish_sample: Option<CycleBalanceSample>,
    },
}

// Decode the largest payloads outside the enum visitor. Release LTO otherwise
// inlines enough map decoding to exceed the replica's Wasm function limit.
// Serde passes the same externally tagged record and expects its field tuple.
macro_rules! event_payload_decoder {
    ($decoder:ident { $($field:ident : $ty:ty),+ $(,)? }) => {
        #[inline(never)]
        fn $decoder<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<($($ty,)+), D::Error> {
            #[derive(Deserialize)]
            struct Payload { $($field: $ty,)+ }

            let payload = Payload::deserialize(deserializer)?;
            Ok(($(payload.$field,)+))
        }
    };
}

event_payload_decoder!(decode_run_started {
    run_id: RunId, origin: RunOrigin, scheduled_time: Option<TimestampMillis>, connected_count: u64, parameters: RunParameters,
    heap_bytes: u64, stable_memory_bytes: u64,
});
event_payload_decoder!(decode_request_prepared {
    run_id: RunId,
    request_id: u64,
    method: String,
    parameters: ReadRequestParameters,
    attempt: u64,
    prepared_at: TimestampMillis,
});
event_payload_decoder!(decode_attempt_finished {
    run_id: RunId, request_id: u64, attempt: u64, started_event_id: EventId, sent: bool, effect_unknown: bool,
    outcome: ReportAttemptOutcome, request_outcome: ReportRequestOutcome, error: Option<ReportIssue>, retry: Option<RetryScheduled>,
});
event_payload_decoder!(decode_proposals_observed {
    run_id: RunId, request_id: u64, attempt: u64, response_event_id: EventId, fetched_at: TimestampMillis,
    previous_event_id: Option<EventId>, start: u64, entries: Vec<ProposalPageObservation>,
});
event_payload_decoder!(decode_run_finished {
    run_id: RunId, run_started_event_id: EventId, revision: u64, outcome: RunEventOutcome,
    termination_reason: Option<RunTerminationReason>, issue_event_id: Option<EventId>,
    last_step: RunStep, unfinished_page: Option<InputPageProgress>, pending_attempts: Option<Vec<PendingRunAttempt>>,
    counts: ReportCounts, voting: RunPartTotals, refresh: RunPartTotals, heap_bytes: u64, stable_memory_bytes: u64,
});
