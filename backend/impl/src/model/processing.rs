use std::{cell::Cell, rc::Rc};

use common_canister_types::TimestampMillis;
use ic_cdk_timers::TimerId;

use super::run_data::RunCheckpoint;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcessingState {
    Scheduled,
    Running,
    Completed,
    Cancelled,
    Interrupted,
}

pub struct ProcessingTimer {
    pub timer_id: TimerId,
    pub checkpoint: RunCheckpoint,
    pub scheduled_time: TimestampMillis,
    pub signal: Rc<Cell<ProcessingState>>,
}

pub struct ProcessingTicket {
    signal: Rc<Cell<ProcessingState>>,
}

impl ProcessingTicket {
    pub fn new(signal: Rc<Cell<ProcessingState>>) -> Self {
        Self { signal }
    }

    pub fn start(&self) -> bool {
        if self.signal.get() != ProcessingState::Scheduled {
            return false;
        }
        self.signal.set(ProcessingState::Running);
        true
    }

    pub fn complete(&self) {
        self.signal.set(ProcessingState::Completed);
    }
}

impl Drop for ProcessingTicket {
    fn drop(&mut self) {
        // Only heap state changes here, including when the timer drops an unpolled future after a trap.
        if matches!(
            self.signal.get(),
            ProcessingState::Scheduled | ProcessingState::Running
        ) {
            self.signal.set(ProcessingState::Interrupted);
        }
    }
}
