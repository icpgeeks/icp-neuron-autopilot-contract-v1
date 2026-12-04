use std::{cell::Cell, time::Duration};

use ic_cdk_timers::TimerId;

use crate::{model::cleanup::CleanupTicket, mutate_state, state::CanisterState};

thread_local! {
    static ARMED: Cell<Option<(CleanupTicket, TimerId)>> = const { Cell::new(None) };
}

pub(crate) fn schedule_pending(state: &CanisterState) {
    let Some(ticket) = state.get_model().next_cleanup() else {
        return;
    };
    if ARMED.get().is_some_and(|(queued, _)| queued == ticket) {
        return;
    }
    clear_armed_timer(state);

    let env = state.get_env();
    let delay = Duration::from_millis(env.settings.processing_step_delay_millis);
    if let Some(timer_id) = env.timer.set_timer(
        delay,
        Box::new(move || {
            mutate_state(|state| process_cleanup(state, ticket));
        }),
    ) {
        ARMED.set(Some((ticket, timer_id)));
    }
}

pub(crate) fn restore_pending(state: &CanisterState) {
    // A trapped or skipped callback can leave its heap registration behind.
    // Recovery always reconstructs the timer from the committed cleanup cursor.
    clear_armed_timer(state);
    schedule_pending(state);
}

fn clear_armed_timer(state: &CanisterState) {
    if let Some((_, timer_id)) = ARMED.take() {
        state.get_env().timer.clear_timer(timer_id);
    }
}

fn process_cleanup(state: &mut CanisterState, ticket: CleanupTicket) {
    if !ARMED.get().is_some_and(|(queued, _)| queued == ticket) {
        return;
    }
    ARMED.set(None);
    if state.get_model_mut().cleanup_batch(ticket) {
        schedule_pending(state);
    }
}
