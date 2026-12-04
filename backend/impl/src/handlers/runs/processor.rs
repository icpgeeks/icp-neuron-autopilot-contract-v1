use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::Pin,
    rc::Rc,
    time::Duration,
};

use common_canister_types::TimestampMillis;
use contract_canister_api::types::{
    events::CycleBalanceSample,
    storage::{ProcessingError, RunOrigin},
};
use futures::future::{AbortHandle, Abortable};

use crate::{
    components::Environment,
    get_env,
    handlers::{health, history_cleanup, schedule},
    model::{
        adaptive_schedule::delivery::Due,
        processing::{ProcessingState, ProcessingTicket, ProcessingTimer},
        run_data::RunCheckpoint,
        runs::RunUpdateError,
    },
    mutate_state, read_state,
    state::CanisterState,
};

use super::factory::get_processor;

pub enum ProcessingResult {
    Continue,
    Schedule { scheduled_time: TimestampMillis },
    Stale,
}

pub type Processor<'a> = Box<
    dyn Fn(
        &'a Environment,
        RunCheckpoint,
        &'a AbortHandle,
    ) -> Pin<Box<dyn Future<Output = Result<ProcessingResult, ProcessingError>> + 'a>>,
>;

pub fn start_run(
    state: &mut CanisterState,
    origin: RunOrigin,
) -> Result<RunCheckpoint, RunUpdateError> {
    let env = state.get_env();
    let now = env.time.get_current_unix_epoch_time_millis();
    let checkpoint = state.get_model_mut().begin_run(now, origin, &env.settings)?;
    schedule::sync_adaptive_timers(state);
    arm_run_processor(state, checkpoint.run_id);
    Ok(checkpoint)
}

pub(crate) fn start_adaptive_run(
    state: &mut CanisterState,
    now: TimestampMillis,
    due: Due,
) -> Result<RunCheckpoint, RunUpdateError> {
    let env = state.get_env();
    let checkpoint = state.get_model_mut()
        .begin_run_with_roles(now, RunOrigin::Timer, &env.settings, Some(due))?;
    arm_run_processor(state, checkpoint.run_id);
    Ok(checkpoint)
}

fn arm_run_processor(state: &mut CanisterState, _run_id: u64) {
    health::ensure_timer(state);
    install_processing_timer(state);
}

pub fn verify_health(state: &mut CanisterState) {
    health::ensure_timer(state);
    let Some(card) = state.get_model().get_active_run() else {
        clear_idle_processing_timer(state);
        history_cleanup::schedule_pending(state);
        schedule::processor_released(state);
        return;
    };
    if let Some(timer) = state.get_model().get_processing_timer() {
        if timer.checkpoint.run_id != card.identity.id {
            // A stale timer's failure cannot terminate a newer run.
            install_processing_timer(state);
            return;
        }
        match timer.signal.get() {
            // Elapsed time is never evidence that an awaiting handler has died.
            ProcessingState::Running => return,
            ProcessingState::Interrupted => {
                let env = state.get_env();
                let now = env.time.get_current_unix_epoch_time_millis();
                state
                    .get_model_mut()
                    .interrupt_run(
                        now,
                        card.checkpoint().expect("Closed active run"),
                        ProcessingError {
                            time: now,
                            message: "Run processor was interrupted".to_owned(),
                        },
                        env.settings.error_message_max_bytes,
                    )
                    .expect("Failed to finalize interrupted run");
                history_cleanup::schedule_pending(state);
                ic_cdk::println!(
                    "Run {} | processor interrupted | run closed",
                    card.identity.id
                );
                schedule_cycle_balance_record(state, card.identity.id);
                clear_idle_processing_timer(state);
                schedule::processor_released(state);
                return;
            }
            ProcessingState::Scheduled => {
                let env = state.get_env();
                let now = env.time.get_current_unix_epoch_time_millis();
                let work = card.work.as_ref().expect("Closed active run");
                if Some(timer.checkpoint) == card.checkpoint()
                    && timer.scheduled_time == work.wake_at
                    && now.saturating_sub(timer.scheduled_time)
                        < env.settings.processing_health_delay_millis
                {
                    return;
                }
            }
            ProcessingState::Completed | ProcessingState::Cancelled => {}
        }
    }
    install_processing_timer(state);
}

fn install_processing_timer(state: &mut CanisterState) {
    if state
        .get_model()
        .get_processing_timer()
        .is_some_and(|timer| timer.signal.get() == ProcessingState::Running)
    {
        return;
    }
    cancel_processing_timer(state);
    let Some(card) = state.get_model().get_active_run() else {
        return;
    };
    let checkpoint = card.checkpoint().expect("Closed active run");
    let scheduled_time = card.work.as_ref().expect("Closed active run").wake_at;
    let env = state.get_env();
    let signal = Rc::new(Cell::new(ProcessingState::Scheduled));
    let (abort_handle, registration) = AbortHandle::new_pair();
    // This ticket must exist before the timer future's first poll, not inside the async body.
    let launch = RefCell::new(Some((
        ProcessingTicket::new(Rc::clone(&signal)),
        registration,
    )));
    let delay = env.time.get_delayed_time_millis(scheduled_time).delay;
    if let Some(timer_id) = env.timer.set_timer(
        Duration::from_millis(delay),
        Box::new(move || {
            if let Some((ticket, registration)) = launch.borrow_mut().take() {
                let abort_handle = abort_handle.clone();
                ic_cdk::futures::spawn_migratory(async move {
                    let _ = Abortable::new(
                        process_run(checkpoint, scheduled_time, ticket, abort_handle),
                        registration,
                    )
                    .await;
                });
            }
        }),
    ) {
        state.get_model_mut().set_processing_timer(ProcessingTimer {
            timer_id,
            checkpoint,
            scheduled_time,
            signal,
        });
    }
}

async fn process_run(
    checkpoint: RunCheckpoint,
    scheduled_time: TimestampMillis,
    ticket: ProcessingTicket,
    abort_handle: AbortHandle,
) {
    if !ticket.start() {
        return;
    }
    let env = get_env();
    let now = env.time.get_current_unix_epoch_time_millis();
    let card = read_state(|state| state.get_model().get_active_run());
    let Some(card) = card.filter(|card| card.checkpoint() == Some(checkpoint)) else {
        ticket.complete();
        mutate_state(verify_health);
        return;
    };
    let work = card.work.as_ref().expect("Closed active run");
    if now < scheduled_time || work.wake_at != scheduled_time {
        ticket.complete();
        mutate_state(verify_health);
        return;
    }

    mutate_state(|state| {
        state
            .get_model_mut()
            .capture_run_start_sample(|| telemetry_sample(&env, now));
    });

    let result = if let Some(processor) = get_processor(&work.position) {
        processor(&env, checkpoint, &abort_handle).await
    } else {
        Err(ProcessingError {
            time: now,
            message: "Run step has no processor".to_owned(),
        })
    };

    mutate_state(|state| {
        if let Some(card) = state
            .get_model()
            .get_active_run()
            .filter(|card| card.identity.id == checkpoint.run_id)
        {
            let current = card.checkpoint().expect("Closed active run");
            let now = env.time.get_current_unix_epoch_time_millis();
            match result {
                Ok(ProcessingResult::Stale) => {}
                Ok(next) => {
                    let wake_at = match next {
                        ProcessingResult::Continue => now
                            .checked_add(env.settings.processing_step_delay_millis)
                            .expect("Processing timestamp overflow"),
                        ProcessingResult::Schedule { scheduled_time } => scheduled_time,
                        ProcessingResult::Stale => unreachable!(),
                    };
                    state
                        .get_model_mut()
                        .update_run(now, current, |update| {
                            update.set_wake_at(wake_at);
                        })
                        .expect("Run changed outside its processor");
                }
                Err(error) => {
                    state
                        .get_model_mut()
                        .interrupt_run(now, current, error, env.settings.error_message_max_bytes)
                        .expect("Failed to finalize interrupted run");
                    ic_cdk::println!("Run {} | processor error | run closed", checkpoint.run_id);
                    schedule_cycle_balance_record(state, checkpoint.run_id);
                }
            }
        } else {
            schedule_cycle_balance_record(state, checkpoint.run_id);
        }
        ticket.complete();
        verify_health(state);
    });
}

pub(crate) fn restore_cycle_balance_record_after_upgrade(state: &mut CanisterState) {
    // A sample taken after upgrade would also include the upgrade's execution.
    state
        .get_model_mut()
        .skip_cycle_balance_finish_sample_after_upgrade();
    schedule_pending_cycle_balance_record(state);
}

pub(crate) fn schedule_pending_cycle_balance_record(state: &CanisterState) {
    if let Some(run_id) = state.get_model().next_cycle_balance_record() {
        schedule_cycle_balance_record(state, run_id);
    }
}

fn schedule_cycle_balance_record(state: &CanisterState, run_id: u64) {
    if !state.get_model().has_pending_cycle_balance_record(run_id) {
        return;
    }
    let env = state.get_env();
    // A later message can see the refund of the closing message's execution reserve.
    env.timer.set_timer(
        Duration::from_millis(env.settings.processing_step_delay_millis),
        Box::new(move || {
            mutate_state(|state| {
                let env = state.get_env();
                let now = env.time.get_current_unix_epoch_time_millis();
                let processed = state
                    .get_model_mut()
                    .record_run_cycle_balances(now, run_id, || telemetry_sample(&env, now));
                if processed {
                    schedule_pending_cycle_balance_record(state);
                }
            });
        }),
    );
}

fn telemetry_sample(env: &Environment, time: TimestampMillis) -> CycleBalanceSample {
    CycleBalanceSample {
        time,
        balance: env.ic.get_canister_metrics().cycles,
    }
}

fn cancel_processing_timer(state: &mut CanisterState) {
    if let Some(timer) = state.get_model_mut().take_processing_timer() {
        // Mark intentional cancellation before clear_timer drops the captured ticket.
        timer.signal.set(ProcessingState::Cancelled);
        state.get_env().timer.clear_timer(timer.timer_id);
    }
}

fn clear_idle_processing_timer(state: &mut CanisterState) {
    if state
        .get_model()
        .get_processing_timer()
        .is_some_and(|timer| timer.signal.get() == ProcessingState::Running)
    {
        return;
    }
    cancel_processing_timer(state);
}
