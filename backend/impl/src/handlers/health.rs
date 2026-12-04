use std::time::Duration;

use crate::{mutate_state, state::CanisterState};

use super::{history_cleanup, runs::processor, schedule};

pub fn ensure_timer(state: &mut CanisterState) {
    if state.get_model().get_activated_storage().is_none()
        || state.get_model().get_health_timer().is_some()
    {
        return;
    }
    let delay = Duration::from_millis(
        state
            .get_env()
            .settings
            .processing_health_check_interval_millis,
    );
    // Keep the recurring check between runs; callbacks remain scheduled after a trap.
    let timer = ic_cdk_timers::set_timer_interval(delay, || async {
        mutate_state(|state| {
            history_cleanup::restore_pending(state);
            processor::verify_health(state);
            schedule::verify_health(state);
            processor::schedule_pending_cycle_balance_record(state);
        });
    });
    state.get_model_mut().set_health_timer(Some(timer));
}
