use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::events::{
        AdaptiveScheduleParameters, ScheduleAppointment, ScheduleReason,
        ScheduleRole, ScheduleTransition, ScheduleTransitionKind,
    },
};
use ic_cdk_timers::TimerId;
use serde::{Deserialize, Serialize};

use super::{
    adaptive_schedule::{
        delivery::{Decision, Delivery, Due, Registration, Role, Trigger},
        Parameters, Reason, Schedule, StartedRun,
    },
    runs::schedule_inputs::RunSummary,
    ActivatedState, ContractModel,
};
use crate::components::Settings;

const ROLES: [Role; 2] = [Role::Ordinary, Role::Backup];

pub(crate) struct AdaptiveTimer {
    pub registration: Registration,
    pub timer_id: TimerId,
}

pub(crate) fn timer_index(role: Role) -> usize {
    match role {
        Role::Ordinary => 0,
        Role::Backup => 1,
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct AdaptiveRuntime {
    parameters: Parameters,
    schedule: Schedule,
    delivery: Delivery,
    active: Option<(u64, StartedRun)>,
}

impl AdaptiveRuntime {
    pub(super) fn new(now: TimestampMillis, settings: &Settings) -> Self {
        let parameters = Parameters::from_settings(settings);
        let mut runtime = Self {
            schedule: Schedule::activate(now, &parameters),
            parameters,
            delivery: Delivery::default(),
            active: None,
        };
        runtime.sync();
        runtime
    }

    fn sync(&mut self) {
        self.delivery.synchronize(
            self.schedule.next_ordinary().map(|next| (next.at, next.reasons == [Reason::Retry])),
            self.schedule.next_backup(&self.parameters),
        );
    }

    fn snapshot(&self) -> Vec<ScheduleAppointment> {
        ROLES.iter().filter_map(|&role| {
            let slot = self.delivery.registration(role)?;
            Some(self.appointment(slot))
        }).collect()
    }

    fn appointment(&self, slot: Registration) -> ScheduleAppointment {
        let (role, main_time, reasons) = match slot.role {
            Role::Ordinary => {
                let reasons = self.schedule.reasons_at(slot.original_due);
                let role = if reasons == [Reason::Retry] {
                    ScheduleRole::Retry
                } else {
                    ScheduleRole::Ordinary
                };
                (role, None, reasons.into_iter().map(event_reason).collect())
            }
            Role::Backup => {
                let main_time = self.schedule.next_backup(&self.parameters).map(|next| next.main_at);
                let reasons = main_time.map(|at| self.schedule.reasons_at(at)).unwrap_or_default();
                let reasons = if reasons.is_empty() {
                    vec![ScheduleReason::IncompleteWork]
                } else {
                    reasons.into_iter().map(event_reason).collect()
                };
                (ScheduleRole::Backup, main_time, reasons)
            }
        };
        ScheduleAppointment {
            role,
            generation: slot.generation,
            previous_generation: None,
            scheduled_time: slot.original_due,
            main_time,
            reasons,
        }
    }

    pub(super) fn run_parameters(&self, due: Option<Due>) -> AdaptiveScheduleParameters {
        AdaptiveScheduleParameters {
            first_delay_millis: self.parameters.first_delay,
            deadline_lead_millis: self.parameters.lead,
            search_delay_millis: self.parameters.search_delay,
            backup_delay_millis: self.parameters.backup_delay,
            retry_delay_millis: self.parameters.retry_delay,
            connect_delay_millis: self.parameters.connect_delay,
            appointment: due.and_then(first_slot).map(|slot| self.appointment(slot)),
        }
    }

    pub(super) fn start(&mut self, run_id: u64, due: Option<Due>) {
        let due = due.unwrap_or_default();
        let result = self.schedule.start_run(
            due.ordinary.map(|slot| slot.original_due),
            due.backup.map(|slot| slot.original_due),
            &self.parameters,
        );
        self.active = Some((run_id, result));
        self.delivery.commit(Decision::Start(due));
        self.sync();
    }

    pub(super) fn finish(&mut self, run_id: u64, summary: RunSummary, now: TimestampMillis) {
        let (active, started) = self.active.take().expect("Missing adaptive run start");
        assert_eq!(active, run_id, "Adaptive run start belongs to a different run");
        self.schedule.finish_run(started, summary, now, &self.parameters);
        self.sync();
    }

    pub(super) fn record_start(
        &self,
        model: &ContractModel,
        now: TimestampMillis,
        published: TimestampMillis,
        before: &[ScheduleAppointment],
        due: Due,
        run: (u64, u64),
    ) {
        let started: Vec<_> = [due.ordinary, due.backup]
            .into_iter()
            .flatten()
            .filter_map(|slot| by_generation(before, slot))
            .collect();
        if let Some(missed) = due.missed_ordinary.and_then(|slot| by_generation(before, slot)) {
            model.adaptive_event(
                now, published, ScheduleTransitionKind::Skipped,
                vec![with_reason(missed, ScheduleReason::LostDelivery)], None,
            );
        }
        model.adaptive_event(
            now, published, ScheduleTransitionKind::Started, started, Some(run),
        );
    }
}

pub(super) fn first_slot(due: Due) -> Option<Registration> {
    [due.ordinary, due.backup].into_iter().flatten().min_by_key(|slot| slot.original_due)
}

fn event_reason(reason: Reason) -> ScheduleReason {
    match reason {
        Reason::Search => ScheduleReason::Search,
        Reason::Deadline => ScheduleReason::Deadline,
        Reason::Connected => ScheduleReason::Connected,
        Reason::Retry => ScheduleReason::Retry,
    }
}

fn by_generation(before: &[ScheduleAppointment], slot: Registration) -> Option<ScheduleAppointment> {
    before.iter().find(|row| row.generation == slot.generation).cloned()
}

fn with_reason(mut appointment: ScheduleAppointment, reason: ScheduleReason) -> ScheduleAppointment {
    appointment.reasons.push(reason);
    appointment
}

impl ContractModel {
    pub(crate) fn selection_changed_for_schedule(&mut self, added: bool, now: TimestampMillis) {
        let Some(mut storage) = self.get_activated_storage().cloned() else { return; };
        let runtime = &mut storage.adaptive;
        let before = runtime.snapshot();
        runtime.schedule.connected(added, now, &runtime.parameters);
        if self.connected.is_empty() {
            runtime.schedule.no_connected_neurons();
        }
        runtime.sync();
        self.publish_adaptive(&mut storage);
        self.save_activated_storage(storage.clone());
        self.record_adaptive_changes(now, &storage, &before, &[]);
    }

    pub(crate) fn adaptive_registration(&self, role: Role) -> Option<Registration> {
        let (slot, waiting) = self.adaptive_registration_state(role)?;
        (!waiting).then_some(slot)
    }

    pub(crate) fn adaptive_registration_state(&self, role: Role) -> Option<(Registration, bool)> {
        let runtime = &self.get_activated_storage()?.adaptive;
        let slot = runtime.delivery.registration(role)?;
        Some((slot, runtime.delivery.is_waiting(slot)))
    }

    pub(crate) fn adaptive_decision(&self, trigger: Trigger, now: TimestampMillis) -> Decision {
        let Some(storage) = self.get_activated_storage() else { return Decision::Ignore; };
        let runtime = &storage.adaptive;
        let busy = storage.active_run_id.is_some() || self.get_processing_timer()
            .is_some_and(|timer| timer.signal.get() == super::processing::ProcessingState::Running);
        runtime.delivery.decide(trigger, now, busy)
    }

    pub(crate) fn defer_adaptive_run(&mut self, now: TimestampMillis, due: Due) {
        let Some(mut storage) = self.get_activated_storage().cloned() else { return; };
        let runtime = &mut storage.adaptive;
        let before = runtime.snapshot();
        if let Some(slot) = due.ordinary.or(due.missed_ordinary) {
            runtime.schedule.skip_primary(slot.original_due, &runtime.parameters);
        }
        runtime.delivery.commit(Decision::Waiting(due));
        runtime.sync();
        self.publish_adaptive(&mut storage);
        let published = storage.schedule.next_run_time;
        self.save_activated_storage(storage.clone());
        if let Some(row) = due.ordinary.and_then(|slot| by_generation(&before, slot)) {
            self.adaptive_event(
                now, published, ScheduleTransitionKind::Skipped, vec![with_reason(row, ScheduleReason::Busy)],
                None,
            );
        }
        if let Some(row) = due.missed_ordinary.and_then(|slot| by_generation(&before, slot)) {
            self.adaptive_event(
                now, published, ScheduleTransitionKind::Skipped,
                vec![with_reason(row, ScheduleReason::LostDelivery)], None,
            );
        }
        if let Some(row) = due.backup.and_then(|slot| by_generation(&before, slot)) {
            self.adaptive_event(
                now, published, ScheduleTransitionKind::Waiting,
                vec![with_reason(row, ScheduleReason::Busy)], None,
            );
        }
        self.record_adaptive_changes(now, &storage, &before, &[due.ordinary, due.missed_ordinary]);
    }

    pub(crate) fn restore_adaptive_after_upgrade(&mut self, now: TimestampMillis) {
        let Some(mut storage) = self.get_activated_storage().cloned() else { return; };
        let runtime = &mut storage.adaptive;
        let before = runtime.snapshot();
        runtime.delivery.restore_after_upgrade(now);
        let mut after = runtime.snapshot();
        for row in &mut after {
            row.previous_generation = before.iter().find(|old| old.role == row.role).map(|old| old.generation);
            row.reasons.push(ScheduleReason::Upgrade);
        }
        self.publish_adaptive(&mut storage);
        self.save_activated_storage(storage.clone());
        self.adaptive_event(
            now, storage.schedule.next_run_time, ScheduleTransitionKind::Recovered, after, None,
        );
    }

    pub(super) fn adaptive_appointments(&self, storage: &ActivatedState) -> Vec<ScheduleAppointment> {
        storage.adaptive.snapshot()
    }

    pub(super) fn publish_adaptive(&self, storage: &mut ActivatedState) {
        if let Some(next) = ROLES.iter()
            .filter_map(|&role| storage.adaptive.delivery.registration(role))
            .map(|slot| slot.original_due)
            .min()
        {
            storage.schedule.next_run_time = next;
        }
    }

    pub(super) fn record_adaptive_changes(
        &self,
        now: TimestampMillis,
        storage: &ActivatedState,
        before: &[ScheduleAppointment],
        consumed: &[Option<Registration>],
    ) {
        let after = self.adaptive_appointments(storage);
        let published = storage.schedule.next_run_time;
        let cancelled = before.iter().filter(|row| {
            !after.iter().any(|slot| slot.generation == row.generation)
                && !consumed.iter().flatten().any(|slot| slot.generation == row.generation)
        }).cloned().collect();
        self.adaptive_event(now, published, ScheduleTransitionKind::Cancelled, cancelled, None);
        let assigned = after.into_iter()
            .filter(|row| !before.iter().any(|slot| slot.generation == row.generation))
            .collect();
        self.adaptive_event(now, published, ScheduleTransitionKind::Assigned, assigned, None);
    }

    fn adaptive_event(
        &self,
        now: TimestampMillis,
        published: TimestampMillis,
        kind: ScheduleTransitionKind,
        appointments: Vec<ScheduleAppointment>,
        run: Option<(u64, u64)>,
    ) {
        let Some(scheduled_time) = appointments.iter().map(|row| row.scheduled_time).min() else { return; };
        self.append_event(now, StorageEvent::AutomaticRunProcessed {
            scheduled_time,
            next_run_time: published,
            run_id: run.map(|(id, _)| id),
            run_started_event_id: run.map(|(_, event_id)| event_id),
            schedule_transition: ScheduleTransition { kind, appointments },
        });
    }
}
