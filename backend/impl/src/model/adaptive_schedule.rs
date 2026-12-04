// The calculation uses whole-run results and explicit clock values.
use common_canister_types::TimestampMillis;
use serde::{Deserialize, Serialize};

use super::runs::schedule_inputs::RunSummary;
use crate::components::Settings;

pub(crate) mod delivery;

const HOUR: u64 = 60 * 60 * 1000;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Parameters {
    pub first_delay: u64,
    pub lead: u64,
    pub search_delay: u64,
    pub backup_delay: u64,
    pub retry_delay: u64,
    pub connect_delay: u64,
}

impl Parameters {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            first_delay: settings.first_automatic_run_delay_millis,
            lead: 12 * HOUR,
            search_delay: 48 * HOUR,
            backup_delay: 6 * HOUR,
            retry_delay: 12 * HOUR,
            connect_delay: 12 * HOUR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Search,
    Deadline,
    Connected,
    Retry,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Appointment {
    pub at: TimestampMillis,
    pub reasons: Vec<Reason>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BackupAppointment {
    pub at: TimestampMillis,
    pub main_at: TimestampMillis,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct StartedRun {
    backup_started: bool,
    retry_due: Option<TimestampMillis>,
    planned_before: Option<BackupAppointment>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Schedule {
    search: Option<TimestampMillis>,
    deadline: Option<TimestampMillis>,
    connect: Option<TimestampMillis>,
    retry: Option<TimestampMillis>,
    retry_waiting: bool,
    pending_backup: Option<BackupAppointment>,
}

impl Schedule {
    pub fn activate(at: TimestampMillis, parameters: &Parameters) -> Self {
        Self {
            search: at.checked_add(parameters.first_delay),
            deadline: None,
            connect: None,
            retry: None,
            retry_waiting: false,
            pending_backup: None,
        }
    }

    pub fn connected(&mut self, added: bool, at: TimestampMillis, parameters: &Parameters) {
        if added {
            self.connect = earlier(self.connect, at.checked_add(parameters.connect_delay));
        }
    }

    pub fn no_connected_neurons(&mut self) {
        self.connect = None;
        self.deadline = None;
    }

    pub fn next_ordinary(&self) -> Option<Appointment> {
        let at = self.candidates().into_iter().filter_map(|(due, _)| due).min()?;
        Some(Appointment { at, reasons: self.reasons_at(at) })
    }

    pub fn reasons_at(&self, at: TimestampMillis) -> Vec<Reason> {
        self.candidates()
            .into_iter()
            .filter_map(|(due, reason)| (due == Some(at)).then_some(reason))
            .collect()
    }

    fn candidates(&self) -> [(Option<TimestampMillis>, Reason); 4] {
        [
            (self.search, Reason::Search),
            (self.deadline, Reason::Deadline),
            (self.connect, Reason::Connected),
            (self.retry, Reason::Retry),
        ]
    }

    pub fn next_backup(&self, parameters: &Parameters) -> Option<BackupAppointment> {
        [self.pending_backup, self.planned_backup(parameters)]
            .into_iter()
            .flatten()
            .min_by_key(|backup| backup.at)
    }

    // The timers supply the original due times of the roles that were delivered.
    // Manual has neither role. A late start keeps its originally planned backup.
    pub fn start_run(
        &mut self,
        ordinary: Option<TimestampMillis>,
        backup: Option<TimestampMillis>,
        parameters: &Parameters,
    ) -> StartedRun {
        let mut started = StartedRun {
            retry_due: self.retry.take(),
            planned_before: self.planned_backup(parameters),
            ..Default::default()
        };

        if let Some(backup) = self.next_backup(parameters).filter(|entry| Some(entry.at) == backup) {
            if self.pending_backup == Some(backup) {
                self.pending_backup = None;
            }
            // An independent backup can be delivered before its missing main.
            self.consume_ordinary(backup.main_at);
            if started.planned_before == Some(backup) {
                started.planned_before = None;
            }
            started.backup_started = true;
        }
        if let Some(at) = ordinary {
            self.consume_primary(at, parameters);
        }
        started
    }

    pub fn skip_primary(&mut self, at: TimestampMillis, parameters: &Parameters) {
        self.consume_primary(at, parameters);
        if self.retry == Some(at) {
            self.retry = None;
            self.retry_waiting = true;
        }
    }

    pub fn finish_run(
        &mut self,
        started: StartedRun,
        summary: RunSummary,
        finished_at: TimestampMillis,
        parameters: &Parameters,
    ) {
        // Future work comes from this run's fresh read, reduced to a single time.
        // An already due voting action contributes only to the completion flag.
        let next_deadline = summary.next_voting_deadline_seconds.and_then(|seconds| {
            let deadline = u128::from(seconds) * 1000;
            if deadline <= u128::from(finished_at) {
                return None;
            }
            let due = TimestampMillis::try_from(
                deadline.saturating_sub(u128::from(parameters.lead)),
            ).ok()?;
            Some(due.max(finished_at))
        });
        if let Some(read_started_at) = summary.complete_read_started_at {
            self.search = read_started_at.checked_add(parameters.search_delay);
            self.deadline = next_deadline;
            self.connect = None;
        } else {
            self.deadline = earlier(self.deadline, next_deadline);
        }

        let retry_waiting = std::mem::take(&mut self.retry_waiting);
        if !summary.needs_another_run() {
            self.pending_backup = None;
            return;
        }

        if let Some(backup) = started.planned_before {
            self.keep_backup(backup);
        }

        // A failed backup and its ordinary retries do not create new backups.
        // If an independent run overlapped an earlier retry, keep that due time
        // while it is still in the future.
        if started.backup_started || started.retry_due.is_some() || retry_waiting
            || (self.next_ordinary().is_none() && self.next_backup(parameters).is_none())
        {
            let previous = started.retry_due.filter(|&due| due > finished_at);
            self.retry = earlier(previous, finished_at.checked_add(parameters.retry_delay));
        }
    }

    fn planned_backup(&self, parameters: &Parameters) -> Option<BackupAppointment> {
        let main_at = earlier(self.search, self.deadline)?;
        let at = main_at.checked_add(parameters.backup_delay)?;
        Some(BackupAppointment { at, main_at })
    }

    fn consume_primary(&mut self, at: TimestampMillis, parameters: &Parameters) {
        if let Some(planned) = self.planned_backup(parameters).filter(|entry| entry.main_at == at) {
            // The earliest outstanding backup will check everyone's work.
            self.keep_backup(planned);
        }
        self.consume_ordinary(at);
    }

    fn keep_backup(&mut self, backup: BackupAppointment) {
        if self.pending_backup.is_none_or(|pending| backup.at < pending.at) {
            self.pending_backup = Some(backup);
        }
    }

    fn consume_ordinary(&mut self, at: TimestampMillis) {
        for due in [&mut self.search, &mut self.deadline, &mut self.connect] {
            if *due == Some(at) {
                *due = None;
            }
        }
    }
}

fn earlier(left: Option<TimestampMillis>, right: Option<TimestampMillis>) -> Option<TimestampMillis> {
    [left, right].into_iter().flatten().min()
}
