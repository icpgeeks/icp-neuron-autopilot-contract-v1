use common_canister_types::TimestampMillis;
use serde::{Deserialize, Serialize};

use super::BackupAppointment;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Role {
    Ordinary,
    Backup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Registration {
    pub generation: u64,
    pub role: Role,
    pub original_due: TimestampMillis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RegisteredBackup {
    registration: Registration,
    main_due: TimestampMillis,
}

#[derive(Clone, Copy)]
pub(crate) enum Trigger {
    Callback(Registration),
    Health,
    ProcessorReleased,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Due {
    pub ordinary: Option<Registration>,
    pub backup: Option<Registration>,
    pub missed_ordinary: Option<Registration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Ignore,
    Rearm(Registration),
    Waiting(Due),
    Start(Due),
}

// The header tracks only deliveries of whole runs, including one waiting backup.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Delivery {
    next_generation: u64,
    ordinary: Option<Registration>,
    ordinary_is_retry: bool,
    backup: Option<RegisteredBackup>,
    waiting: Option<Registration>,
    restore_ordinary_first: Option<Registration>,
}

impl Delivery {
    pub fn synchronize(
        &mut self,
        ordinary_due: Option<(TimestampMillis, bool)>,
        backup: Option<BackupAppointment>,
    ) {
        if self.ordinary.map(|entry| (entry.original_due, self.ordinary_is_retry)) != ordinary_due {
            self.ordinary_is_retry = ordinary_due.is_some_and(|(_, retry)| retry);
            self.ordinary = ordinary_due.map(|(due, _)| self.allocate(Role::Ordinary, due));
            self.restore_ordinary_first = None;
        }
        let previous_backup = self.backup.map(|entry| BackupAppointment {
            at: entry.registration.original_due,
            main_at: entry.main_due,
        });
        if previous_backup != backup {
            self.backup = backup.map(|entry| RegisteredBackup {
                registration: self.allocate(Role::Backup, entry.at),
                main_due: entry.main_at,
            });
            self.waiting = None;
            self.restore_ordinary_first = None;
        }
    }

    pub fn registration(&self, role: Role) -> Option<Registration> {
        match role {
            Role::Ordinary => self.ordinary,
            Role::Backup => self.backup.map(|entry| entry.registration),
        }
    }

    pub fn is_waiting(&self, registration: Registration) -> bool {
        self.waiting == Some(registration)
    }

    pub fn restore_after_upgrade(&mut self, now: TimestampMillis) {
        let old_ordinary = self.ordinary;
        let old_backup = self.backup;
        let backup_was_waiting = old_backup
            .is_some_and(|backup| self.waiting == Some(backup.registration));
        self.ordinary =
            old_ordinary.map(|entry| self.allocate(Role::Ordinary, entry.original_due));
        self.backup = old_backup.map(|entry| RegisteredBackup {
            registration: self.allocate(Role::Backup, entry.registration.original_due),
            main_due: entry.main_due,
        });
        self.waiting = self.backup
            .filter(|_| backup_was_waiting)
            .map(|backup| backup.registration);
        // Upgrade proves the old timer registrations are gone. Only restore
        // primary-first for the two slots that belong to the same appointment.
        self.restore_ordinary_first = self.ordinary.filter(|ordinary| {
            self.backup.is_some_and(|backup| {
                ordinary.original_due == backup.main_due && backup.registration.original_due <= now
            })
        });
    }

    pub fn decide(&self, trigger: Trigger, now: TimestampMillis, busy: bool) -> Decision {
        if let Trigger::Callback(callback) = trigger {
            if self.registration(callback.role) != Some(callback) || self.is_waiting(callback) {
                return Decision::Ignore;
            }
            if now < callback.original_due {
                return Decision::Rearm(callback);
            }
        }

        let ordinary = self.ordinary.filter(|entry| entry.original_due <= now);
        let backup = self.backup.filter(|entry| entry.registration.original_due <= now);
        if matches!(trigger, Trigger::ProcessorReleased) && self.waiting.is_none() {
            return Decision::Ignore;
        }

        let mut due = Due {
            ordinary,
            backup: backup.map(|entry| entry.registration),
            missed_ordinary: None,
        };
        if let (Some(ordinary), Some(backup)) = (ordinary, backup) {
            if ordinary.original_due == backup.main_due && ordinary.original_due < backup.registration.original_due {
                if self.restore_ordinary_first == Some(ordinary) && !busy {
                    due.backup = None;
                } else {
                    due.ordinary = None;
                    due.missed_ordinary = Some(ordinary);
                }
            }
        }

        if busy && due.backup == self.waiting {
            due.backup = None;
        }
        if due == Due::default() {
            Decision::Ignore
        } else if busy {
            Decision::Waiting(due)
        } else {
            Decision::Start(due)
        }
    }

    // Apply after the caller handles the decision and commits the corresponding
    // calculation and Events in the same message.
    pub fn commit(&mut self, decision: Decision) {
        match decision {
            Decision::Start(due) => {
                self.consume_ordinary(due);
                if due.backup.is_some() && self.registration(Role::Backup) == due.backup {
                    self.backup = None;
                    self.waiting = None;
                    self.restore_ordinary_first = None;
                }
            }
            Decision::Waiting(due) => {
                self.consume_ordinary(due);
                if due.backup.is_some() && self.registration(Role::Backup) == due.backup {
                    self.waiting = due.backup;
                }
            }
            Decision::Ignore | Decision::Rearm(_) => {}
        }
    }

    fn consume_ordinary(&mut self, due: Due) {
        if self.ordinary.is_some() && self.ordinary == due.ordinary.or(due.missed_ordinary) {
            self.ordinary = None;
            self.restore_ordinary_first = None;
        }
    }

    fn allocate(&mut self, role: Role, original_due: TimestampMillis) -> Registration {
        self.next_generation = self.next_generation.checked_add(1).expect("Schedule generation exhausted");
        Registration {
            generation: self.next_generation,
            role,
            original_due,
        }
    }
}
