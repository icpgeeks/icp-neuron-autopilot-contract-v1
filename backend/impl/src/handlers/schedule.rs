use std::time::Duration;

use crate::{
    handlers::{health, runs::processor},
    model::{
        adaptive_runtime::{timer_index, AdaptiveTimer},
        adaptive_schedule::delivery::{Decision, Registration, Role, Trigger},
    },
    mutate_state,
    state::CanisterState,
};

pub fn restore_timer(state: &mut CanisterState) {
    sync_adaptive_timers(state);
    health::ensure_timer(state);
}

pub fn restore_after_upgrade(state: &mut CanisterState) {
    let now = state.get_env().time.get_current_unix_epoch_time_millis();
    state.get_model_mut().restore_adaptive_after_upgrade(now);
    restore_timer(state);
}

pub fn verify_health(state: &mut CanisterState) {
    verify_adaptive_health(state);
}

const ADAPTIVE_ROLES: [Role; 2] = [Role::Ordinary, Role::Backup];

pub(crate) fn sync_adaptive_timers(state: &mut CanisterState) {
    let env = state.get_env();
    for role in ADAPTIVE_ROLES {
        let index = timer_index(role);
        let wanted = state.get_model().adaptive_registration(role);
        if state.get_model().adaptive_timers[index].as_ref().map(|timer| timer.registration) == wanted {
            continue;
        }
        if let Some(previous) = state.get_model_mut().adaptive_timers[index].take() {
            env.timer.clear_timer(previous.timer_id);
        }
        if let Some(registration) = wanted {
            let delay = env.time.get_delayed_time_millis(registration.original_due).delay;
            let timer_id = env.timer.set_timer(
                Duration::from_millis(delay),
                Box::new(move || adaptive_callback(registration)),
            );
            state.get_model_mut().adaptive_timers[index] = timer_id.map(|timer_id| AdaptiveTimer {
                registration,
                timer_id,
            });
        }
    }
}

fn adaptive_callback(registration: Registration) {
    mutate_state(|state| {
        let index = timer_index(registration.role);
        if state.get_model().adaptive_timers[index].as_ref()
            .is_none_or(|timer| timer.registration != registration)
        {
            return;
        }
        state.get_model_mut().adaptive_timers[index] = None;
        process_adaptive_due(state, Trigger::Callback(registration));
    });
}

fn verify_adaptive_health(state: &mut CanisterState) {
    let env = state.get_env();
    let now = env.time.get_current_unix_epoch_time_millis();
    let model = state.get_model();
    let overdue = ADAPTIVE_ROLES.into_iter().any(|role| {
        let Some(slot) = model.adaptive_registration(role) else { return false; };
        if slot.original_due > now {
            return false;
        }
        model.adaptive_timers[timer_index(role)].as_ref()
            .is_none_or(|timer| timer.registration != slot)
            || now - slot.original_due >= env.settings.processing_health_delay_millis
    });
    if overdue {
        process_adaptive_due(state, Trigger::Health);
    } else {
        sync_adaptive_timers(state);
    }
}

pub(crate) fn processor_released(state: &mut CanisterState) {
    process_adaptive_due(state, Trigger::ProcessorReleased);
}

pub(crate) fn process_adaptive_due(state: &mut CanisterState, trigger: Trigger) {
    let now = state.get_env().time.get_current_unix_epoch_time_millis();
    let decision = state.get_model().adaptive_decision(trigger, now);
    match decision {
        Decision::Ignore | Decision::Rearm(_) => {}
        Decision::Waiting(due) => state.get_model_mut().defer_adaptive_run(now, due),
        Decision::Start(due) => {
            processor::start_adaptive_run(state, now, due)
                .expect("Adaptive start was checked against the active processor");
        }
    }
    sync_adaptive_timers(state);
}
