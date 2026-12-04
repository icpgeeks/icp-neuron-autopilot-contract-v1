use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{AdaptiveScheduleParameters, EventId, RunEventOutcome, RunParameters},
        storage::{FallbackVote, RunOutcome},
    },
};

use super::EventLog;
use crate::components::Settings;

pub(super) fn append_storage_event(
    log: &EventLog,
    time: TimestampMillis,
    event: StorageEvent,
) -> EventId {
    log.append(time, event)
}

pub(super) fn run_outcome(outcome: &RunOutcome) -> RunEventOutcome {
    match outcome {
        RunOutcome::Success => RunEventOutcome::Success,
        RunOutcome::PartialSuccess => RunEventOutcome::PartialSuccess,
        RunOutcome::Failed(_) => RunEventOutcome::Failed,
    }
}

pub(super) fn run_parameters(
    settings: &Settings,
    fallback_vote: FallbackVote,
    adaptive_schedule: AdaptiveScheduleParameters,
) -> RunParameters {
    let size = |value| u64::try_from(value).expect("Run parameter exceeds u64");
    RunParameters {
        contract_version: env!("CARGO_PKG_VERSION").to_owned(),
        governance_canister_id: settings.governance_canister_id,
        fallback_vote,
        fallback_window_millis: settings.fallback_window_millis,
        refresh_window_permyriad: settings.refresh_window_permyriad,
        neurons_page_size: settings.neurons_page_size,
        proposals_page_size: settings.proposals_page_size,
        governance_timeout_seconds: settings.governance_timeout_seconds,
        governance_retry_delays_millis: settings.governance_retry_delays_millis.clone(),
        action_concurrency: size(settings.action_concurrency),
        action_poll_max_records: size(settings.action_poll_max_records),
        action_poll_max_bytes: size(settings.action_poll_max_bytes),
        processing_batch_max_records: size(settings.processing_batch_max_records),
        processing_batch_max_bytes: size(settings.processing_batch_max_bytes),
        processing_batch_metadata_max_bytes: size(settings.processing_batch_metadata_max_bytes),
        governance_response_max_bytes: size(settings.governance_response_max_bytes),
        governance_decoding_quota: size(settings.governance_decoding_quota),
        governance_skipping_quota: size(settings.governance_skipping_quota),
        error_message_max_bytes: size(settings.error_message_max_bytes),
        processing_step_delay_millis: settings.processing_step_delay_millis,
        processing_health_delay_millis: settings.processing_health_delay_millis,
        adaptive_schedule,
    }
}
