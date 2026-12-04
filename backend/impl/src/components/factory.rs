use common_canister_impl::components::{ic::IcImpl, time::TimeImpl, timer::TimerImpl};
use std::rc::Rc;

use super::{Environment, Settings};

const ERROR_MESSAGE_MAX_BYTES: usize = 1024;
pub(crate) const RUN_HISTORY_RETENTION_LIMIT: Option<u64> = Some(60);

pub fn create_environment(root_public_key_raw: Vec<u8>) -> Environment {
    Environment {
        ic: Rc::new(IcImpl::new(root_public_key_raw)),
        time: Rc::new(TimeImpl {}),
        timer: Rc::new(TimerImpl {}),
        settings: Settings {
            warning_cycles_percent: 23,
            critical_cycles_percent: 14,
            max_events_per_page: 100,
            activation_lock_retry_delay_millis: 120_000,
            first_automatic_run_delay_millis: 12 * 60 * 60 * 1000,
            processing_health_check_interval_millis: 5 * 60 * 60 * 1000,
            processing_health_delay_millis: 300_000,
            processing_step_delay_millis: 1,
            governance_canister_id: candid::Principal::from_text(
                common_canister_impl::components::nns::api::NNS_GOVERNANCE_CANISTER_ID,
            )
            .expect("Invalid Governance canister ID"),
            governance_timeout_seconds: 300,
            neurons_page_size: 50,
            bulk_neuron_selection_limit: 10_000,
            proposals_page_size: 100,
            fallback_window_millis: 24 * 60 * 60 * 1000,
            refresh_window_permyriad: 1667,
            action_concurrency: 4,
            action_poll_max_records: 16,
            action_poll_max_bytes: 8 * 1024,
            governance_retry_delays_millis: vec![5_000, 30_000],
            processing_batch_max_records: 100,
            processing_batch_max_bytes: 64 * 1024,
            processing_batch_metadata_max_bytes: 4 * 1024,
            governance_response_max_bytes: 1024 * 1024,
            governance_decoding_quota: 20_000_000,
            governance_skipping_quota: 2_000_000,
            error_message_max_bytes: ERROR_MESSAGE_MAX_BYTES,
            report_max_records_per_page: 20,
        },
    }
}
