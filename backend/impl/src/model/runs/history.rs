use common_canister_impl::stable_structures::CBor;
use contract_canister_api::{
    get_run_history::RunHistoryFilter,
    types::{events::RunEventOutcome, storage::RunId},
};
use ic_stable_structures::StableBTreeMap;
use serde::{Deserialize, Serialize};

use crate::components::factory::RUN_HISTORY_RETENTION_LIMIT;
use crate::model::cleanup::CleanupCursor;

use super::{super::events::run_outcome, RunCard, RunFinish, RunsStorage, VM};

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub(super) struct HistoryBounds {
    pub(super) first: u64,
    pub(super) next: u64,
}

impl HistoryBounds {
    pub(super) fn len(self) -> u64 {
        self.next - self.first
    }

    fn append(&mut self) -> u64 {
        let position = self.next;
        self.next = position.checked_add(1).expect("History position exhausted");
        position
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct HistoryState {
    pub(super) next_run_id: RunId,
    hidden_through: RunId,
    bounds: [HistoryBounds; 4],
}

impl HistoryState {
    pub(super) fn new() -> Self {
        Self {
            next_run_id: 1,
            hidden_through: 0,
            bounds: [HistoryBounds::default(); 4],
        }
    }
}

fn filter_slot(filter: RunHistoryFilter) -> usize {
    match filter {
        RunHistoryFilter::All => 0,
        RunHistoryFilter::Completed => 1,
        RunHistoryFilter::Partial => 2,
        RunHistoryFilter::Failed => 3,
    }
}

#[derive(Deserialize, Serialize)]
pub(in crate::model) struct EvictedRun {
    pub(in crate::model) run_id: RunId,
    pub(super) all_position: u64,
    pub(super) outcome: RunEventOutcome,
    pub(super) outcome_position: u64,
}

#[derive(Deserialize, Serialize)]
pub(in crate::model) struct PendingEviction {
    pub(super) run: EvictedRun,
    pub(in crate::model) event_count: u64,
    pub(in crate::model) cursor: CleanupCursor,
}

impl RunsStorage {
    pub(super) fn verify_history_state(&self) {
        let state = self.history_state.get().0;
        assert!(
            state.next_run_id != 1 || self.cards.is_empty(),
            "This run history schema requires a clean installation"
        );
        if let Some(limit) = RUN_HISTORY_RETENTION_LIMIT {
            assert!(limit > 0, "Run history limit must be positive");
            // Closing advances at most one slot. A smaller policy needs a transition
            // if the existing window no longer fits it.
            assert!(
                state.bounds[filter_slot(RunHistoryFilter::All)].len() <= limit,
                "The stored history exceeds the configured window"
            );
        }
    }

    pub fn next_run_id(&self) -> RunId {
        self.history_state.get().0.next_run_id
    }

    pub fn is_evicted(&self, run_id: RunId) -> bool {
        run_id != 0 && run_id <= self.history_state.get().0.hidden_through
    }

    pub(super) fn history_bounds(&self, filter: RunHistoryFilter) -> HistoryBounds {
        self.history_state.get().0.bounds[filter_slot(filter)]
    }

    pub(super) fn history_index(&self, filter: RunHistoryFilter) -> &StableBTreeMap<u64, RunId, VM> {
        match filter {
            RunHistoryFilter::All => &self.history,
            RunHistoryFilter::Completed => &self.completed_history,
            RunHistoryFilter::Partial => &self.partial_history,
            RunHistoryFilter::Failed => &self.failed_history,
        }
    }

    pub(super) fn history_index_mut(
        &mut self,
        filter: RunHistoryFilter,
    ) -> &mut StableBTreeMap<u64, RunId, VM> {
        match filter {
            RunHistoryFilter::All => &mut self.history,
            RunHistoryFilter::Completed => &mut self.completed_history,
            RunHistoryFilter::Partial => &mut self.partial_history,
            RunHistoryFilter::Failed => &mut self.failed_history,
        }
    }

    pub(in crate::model) fn finish(
        &mut self,
        mut card: RunCard,
        finish: RunFinish,
    ) -> Option<EvictedRun> {
        let run_id = card.identity.id;
        let outcome = outcome_filter(run_outcome(&finish.outcome));
        let mut state = self.history_state.get().0;
        let all_slot = filter_slot(RunHistoryFilter::All);
        let all_position = state.bounds[all_slot].append();
        let outcome_position = state.bounds[filter_slot(outcome)].append();
        // Pending row phases keep their meaning with the terminal result.
        // Closing a run never scans or rewrites report rows.
        card.finished = Some(finish);
        card.work = None;
        self.cards.insert(run_id, CBor(card));
        assert!(
            self.history.insert(all_position, run_id).is_none(),
            "Duplicate history position"
        );
        assert!(
            self.history_index_mut(outcome)
                .insert(outcome_position, run_id)
                .is_none(),
            "Duplicate outcome position"
        );

        let evicted = RUN_HISTORY_RETENTION_LIMIT
            .filter(|&limit| state.bounds[all_slot].len() > limit)
            .map(|_| self.advance_history_start(&mut state));
        self.history_state.set(CBor(state));
        evicted
    }

    fn advance_history_start(&self, state: &mut HistoryState) -> EvictedRun {
        let all_slot = filter_slot(RunHistoryFilter::All);
        let all_position = state.bounds[all_slot].first;
        let run_id = self.history.get(&all_position).expect("Missing oldest run");
        assert_eq!(
            state.hidden_through.checked_add(1),
            Some(run_id),
            "Nonconsecutive evicted RunId"
        );
        let card = self.get(run_id).expect("Missing oldest run card");
        let finish = card.finished.expect("Oldest run is not finished");
        let outcome = run_outcome(&finish.outcome);
        let filter = outcome_filter(outcome);
        let bounds = &mut state.bounds[filter_slot(filter)];
        let outcome_position = bounds.first;
        assert_eq!(self.history_index(filter).get(&outcome_position), Some(run_id));
        bounds.first += 1;
        state.bounds[all_slot].first += 1;
        state.hidden_through = run_id;
        EvictedRun {
            run_id,
            all_position,
            outcome,
            outcome_position,
        }
    }

    pub(in crate::model) fn enqueue_evicted(&mut self, run: EvictedRun, event_count: u64) {
        assert!(self.is_evicted(run.run_id), "Cleanup requires a hidden run");
        assert!(
            self.evicted_runs
                .insert(
                    run.run_id,
                    CBor(PendingEviction {
                        run,
                        event_count,
                        cursor: CleanupCursor::default(),
                    }),
                )
                .is_none(),
            "Duplicate run cleanup job"
        );
    }
}

pub(super) fn outcome_filter(outcome: RunEventOutcome) -> RunHistoryFilter {
    match outcome {
        RunEventOutcome::Success => RunHistoryFilter::Completed,
        RunEventOutcome::PartialSuccess => RunHistoryFilter::Partial,
        RunEventOutcome::Failed => RunHistoryFilter::Failed,
    }
}
