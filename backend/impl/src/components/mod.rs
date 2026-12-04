use common_canister_impl::components::{ic::Ic, time::Time, timer::Timer};
use std::rc::Rc;

#[cfg(not(any(network = "local", network = "test")))]
pub mod factory;

#[cfg(network = "local")]
#[path = "../../../../generated/factory_local.rs"]
pub mod factory;

#[cfg(network = "test")]
#[path = "../../../../generated/factory_test.rs"]
pub mod factory;

pub mod governance;

pub struct Settings {
    pub warning_cycles_percent: u128,
    pub critical_cycles_percent: u128,
    pub max_events_per_page: u64,
    pub activation_lock_retry_delay_millis: u64,
    pub first_automatic_run_delay_millis: u64,
    pub processing_health_check_interval_millis: u64,
    pub processing_health_delay_millis: u64,
    pub processing_step_delay_millis: u64,
    pub governance_canister_id: candid::Principal,
    pub governance_timeout_seconds: u32,
    pub neurons_page_size: u64,
    pub bulk_neuron_selection_limit: u64,
    pub proposals_page_size: u64,
    pub fallback_window_millis: u64,
    pub refresh_window_permyriad: u64,
    pub action_concurrency: usize,
    pub action_poll_max_records: usize,
    pub action_poll_max_bytes: usize,
    pub governance_retry_delays_millis: Vec<u64>,
    pub processing_batch_max_records: usize,
    pub processing_batch_max_bytes: usize,
    pub processing_batch_metadata_max_bytes: usize,
    pub governance_response_max_bytes: usize,
    pub governance_decoding_quota: usize,
    pub governance_skipping_quota: usize,
    pub error_message_max_bytes: usize,
    pub report_max_records_per_page: u64,
}

pub struct Environment {
    pub ic: Rc<dyn Ic>,
    pub time: Rc<dyn Time>,
    pub timer: Rc<dyn Timer>,
    pub settings: Settings,
}
