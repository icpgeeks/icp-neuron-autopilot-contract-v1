use contract_canister_api::types::storage::RunId;
use serde::{Deserialize, Serialize};

use super::{runs::cleanup::remove_first, ContractModel};

const MAX_ROWS_PER_BATCH: u64 = 1_024;
const MAX_BYTES_PER_BATCH: u64 = 8 * 1024 * 1024;
#[cfg(target_arch = "wasm32")]
const CLEANUP_INSTRUCTION_STOP: u64 = 18_000_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CleanupTicket {
    pub(super) run_id: RunId,
    pub(super) revision: u64,
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct CleanupCursor {
    pub(super) revision: u64,
    pub(super) phase: CleanupPhase,
    pub(super) event_position: u64,
    pub(super) following_after: Option<u64>,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub(super) enum CleanupPhase {
    #[default]
    Events,
    Neurons,
    NeuronSources,
    Proposals,
    ProposalSources,
    Ballots,
    Requests,
    Attempts,
    Issues,
    ReadyActions,
    Retries,
    History,
    OutcomeHistory,
    Following,
    CycleBalances,
    Card,
    Done,
}

impl CleanupPhase {
    fn next(self) -> Self {
        match self {
            Self::Events => Self::Neurons,
            Self::Neurons => Self::NeuronSources,
            Self::NeuronSources => Self::Proposals,
            Self::Proposals => Self::ProposalSources,
            Self::ProposalSources => Self::Ballots,
            Self::Ballots => Self::Requests,
            Self::Requests => Self::Attempts,
            Self::Attempts => Self::Issues,
            Self::Issues => Self::ReadyActions,
            Self::ReadyActions => Self::Retries,
            Self::Retries => Self::History,
            Self::History => Self::OutcomeHistory,
            Self::OutcomeHistory => Self::Following,
            Self::Following => Self::CycleBalances,
            Self::CycleBalances => Self::Card,
            Self::Card | Self::Done => Self::Done,
        }
    }
}

pub(super) enum CleanupStep {
    Worked,
    NextPhase,
    OutOfBudget,
}

pub(super) struct CleanupBudget {
    rows: u64,
    bytes: u64,
}

impl CleanupBudget {
    pub(super) fn consume(&mut self, rows: u64, bytes: u64) -> bool {
        if rows > self.rows || bytes > self.bytes {
            return false;
        }
        self.rows -= rows;
        self.bytes -= bytes;
        true
    }

    fn can_continue(&self) -> bool {
        if self.rows == 0 || self.bytes == 0 {
            return false;
        }
        #[cfg(target_arch = "wasm32")]
        {
            // Leave headroom for the last bounded tree operation and cursor write
            // below the 20-billion-instruction budget measured for updates.
            ic_cdk::api::instruction_counter() < CLEANUP_INSTRUCTION_STOP
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            true
        }
    }
}

impl ContractModel {
    pub(crate) fn next_cleanup(&self) -> Option<CleanupTicket> {
        self.runs.cleanup_ticket()
    }

    pub(crate) fn cleanup_batch(&mut self, ticket: CleanupTicket) -> bool {
        let Some(mut job) = self.runs.cleanup_job(ticket) else {
            return false;
        };
        let run_id = ticket.run_id;
        let mut budget = CleanupBudget {
            rows: MAX_ROWS_PER_BATCH,
            bytes: MAX_BYTES_PER_BATCH,
        };
        let mut progressed = false;
        while budget.can_continue() {
            let step = match job.cursor.phase {
                CleanupPhase::Events => {
                    if job.cursor.event_position == job.event_count {
                        CleanupStep::NextPhase
                    } else {
                        let step = self.events.cleanup_event(
                            run_id,
                            job.cursor.event_position,
                            &mut budget,
                        );
                        if matches!(step, CleanupStep::Worked) {
                            job.cursor.event_position += 1;
                        }
                        step
                    }
                }
                CleanupPhase::CycleBalances => {
                    remove_first(&mut self.pending_cycle_balances, run_id..=run_id, &mut budget)
                }
                CleanupPhase::Done => break,
                _ => self.runs.cleanup_run_step(&mut job, &mut budget),
            };
            match step {
                CleanupStep::Worked => progressed = true,
                CleanupStep::NextPhase => {
                    job.cursor.phase = job.cursor.phase.next();
                    progressed = true;
                }
                CleanupStep::OutOfBudget => break,
            }
        }
        // Every supported individual row fits a fresh budget. A trap leaves
        // both the data and cursor in their previous state for health recovery.
        assert!(progressed, "Run cleanup made no progress");
        self.runs.save_cleanup_progress(ticket, job);
        true
    }
}
