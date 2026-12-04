use common_canister_impl::stable_structures::CBor;
use common_canister_types::TimestampMillis;
use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::{
        events::{CycleBalanceSample, EventId},
        storage::RunId,
    },
};
use ic_stable_structures::{
    memory_manager::{MemoryId, MemoryManager},
    StableBTreeMap,
};
use serde::{Deserialize, Serialize};

use super::{ContractModel, RM, VM};

const PENDING_CYCLE_BALANCES_MEMORY_ID: u8 = 26;

#[derive(Deserialize, Serialize)]
pub(super) struct PendingRunCycleBalances {
    run_finished_event_id: EventId,
    start_sample: Option<CycleBalanceSample>,
    collect_finish_sample: bool,
}

pub(super) fn open(
    manager: &MemoryManager<RM>,
) -> StableBTreeMap<RunId, CBor<PendingRunCycleBalances>, VM> {
    StableBTreeMap::init(manager.get(MemoryId::new(PENDING_CYCLE_BALANCES_MEMORY_ID)))
}

impl ContractModel {
    pub(crate) fn capture_run_start_sample(
        &mut self,
        sample: impl FnOnce() -> CycleBalanceSample,
    ) -> Option<CycleBalanceSample> {
        if self.run_start_sample.is_some() {
            return None;
        }
        let sample = sample();
        self.run_start_sample = Some(sample);
        Some(sample)
    }

    pub(super) fn enqueue_run_cycle_balances(
        &mut self,
        run_id: RunId,
        run_finished_event_id: EventId,
        collect_finish_sample: bool,
    ) {
        assert!(
            self.pending_cycle_balances
                .insert(
                    run_id,
                    CBor(PendingRunCycleBalances {
                        run_finished_event_id,
                        start_sample: self.run_start_sample.take(),
                        collect_finish_sample,
                    }),
                )
                .is_none(),
            "Run already has a pending cycle measurement"
        );
    }

    pub(super) fn skip_cycle_balance_finish_sample(&mut self, run_id: RunId) {
        if let Some(mut pending) = self.pending_cycle_balances.get(&run_id) {
            if pending.0.collect_finish_sample {
                pending.0.collect_finish_sample = false;
                self.pending_cycle_balances.insert(run_id, pending);
            }
        }
    }

    pub(crate) fn skip_cycle_balance_finish_sample_after_upgrade(&mut self) {
        if let Some(run_id) = self.get_activated_storage().and_then(|storage| storage.last_run_id) {
            self.skip_cycle_balance_finish_sample(run_id);
        }
    }

    pub(crate) fn next_cycle_balance_record(&self) -> Option<RunId> {
        self.pending_cycle_balances.keys().next()
    }

    pub(crate) fn has_pending_cycle_balance_record(&self, run_id: RunId) -> bool {
        self.pending_cycle_balances.contains_key(&run_id)
    }

    pub(crate) fn record_run_cycle_balances(
        &mut self,
        time: TimestampMillis,
        run_id: RunId,
        sample: impl FnOnce() -> CycleBalanceSample,
    ) -> bool {
        if self.runs.is_evicted(run_id) {
            return self.pending_cycle_balances.remove(&run_id).is_some();
        }
        let Some(CBor(pending)) = self.pending_cycle_balances.get(&run_id) else {
            return false;
        };
        if let Some(finish) = self.runs.get(run_id).and_then(|card| card.finished) {
            let comparable = pending.collect_finish_sample
                && time >= finish.finished_at
                && self.get_activated_storage().is_some_and(|storage| {
                    storage.active_run_id.is_none() && storage.last_run_id == Some(run_id)
                });
            self.append_event(
                time,
                StorageEvent::RunCycleBalancesRecorded {
                    run_id,
                    run_finished_event_id: pending.run_finished_event_id,
                    start_sample: pending.start_sample,
                    finish_sample: comparable.then(sample),
                },
            );
        }
        // The fact and job removal commit together. A trap leaves a job for health recovery.
        self.pending_cycle_balances.remove(&run_id);
        true
    }
}
