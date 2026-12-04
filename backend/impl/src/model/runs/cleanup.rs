use std::ops::RangeBounds;

use common_canister_impl::stable_structures::CBor;
use contract_canister_api::types::storage::RunId;
use ic_stable_structures::{StableBTreeMap, Storable};

use super::{
    history::{outcome_filter, PendingEviction},
    RunsStorage, VM,
};
use crate::model::cleanup::{CleanupBudget, CleanupPhase, CleanupStep, CleanupTicket};

impl RunsStorage {
    pub(in crate::model) fn cleanup_ticket(&self) -> Option<CleanupTicket> {
        let head = self.evicted_runs.iter().next()?;
        Some(CleanupTicket {
            run_id: *head.key(),
            revision: head.value().0.cursor.revision,
        })
    }

    pub(in crate::model) fn cleanup_job(&self, ticket: CleanupTicket) -> Option<PendingEviction> {
        let head = self.evicted_runs.iter().next()?;
        let run_id = *head.key();
        if run_id != ticket.run_id || !self.is_evicted(run_id) {
            return None;
        }
        let job = head.value().0;
        assert_eq!(job.run.run_id, run_id, "Cleanup job has a mismatched RunId");
        (job.cursor.revision == ticket.revision).then_some(job)
    }

    pub(in crate::model) fn save_cleanup_progress(
        &mut self,
        ticket: CleanupTicket,
        mut job: PendingEviction,
    ) {
        if matches!(job.cursor.phase, CleanupPhase::Done) {
            self.evicted_runs
                .remove(&ticket.run_id)
                .expect("Completed cleanup job is missing");
        } else {
            job.cursor.revision = ticket.revision.checked_add(1).expect("Cleanup revision exhausted");
            self.evicted_runs.insert(ticket.run_id, CBor(job));
        }
    }

    pub(in crate::model) fn cleanup_run_step(
        &mut self,
        job: &mut PendingEviction,
        budget: &mut CleanupBudget,
    ) -> CleanupStep {
        let run_id = job.run.run_id;
        let entities = (run_id, 0)..=(run_id, u64::MAX);
        let pairs = (run_id, (0, 0))..=(run_id, (u64::MAX, u64::MAX));
        // Deletion itself advances a table phase. Every next lookup seeks
        // the first remaining key in this run, without scanning older runs.
        match job.cursor.phase {
            CleanupPhase::Neurons => remove_first(&mut self.records.neurons, entities, budget),
            CleanupPhase::NeuronSources => {
                remove_first(&mut self.records.neuron_sources, entities, budget)
            }
            CleanupPhase::Proposals => remove_first(&mut self.records.proposals, entities, budget),
            CleanupPhase::ProposalSources => {
                remove_first(&mut self.records.proposal_sources, entities, budget)
            }
            CleanupPhase::Ballots => remove_first(&mut self.records.ballots, pairs, budget),
            CleanupPhase::Requests => remove_first(&mut self.records.requests, entities, budget),
            CleanupPhase::Attempts => remove_first(&mut self.records.attempts, pairs, budget),
            CleanupPhase::Issues => remove_first(&mut self.records.issues, entities, budget),
            CleanupPhase::ReadyActions => remove_first(
                &mut self.records.ready_actions,
                (run_id, (0, 0, (0, 0)))..=(run_id, (u8::MAX, u64::MAX, (u64::MAX, u64::MAX))),
                budget,
            ),
            CleanupPhase::Retries => remove_first(&mut self.records.action_retries, pairs, budget),
            CleanupPhase::History => {
                remove_history_position(&mut self.history, job.run.all_position, run_id, budget)
            }
            CleanupPhase::OutcomeHistory => {
                let index = self.history_index_mut(outcome_filter(job.run.outcome));
                remove_history_position(index, job.run.outcome_position, run_id, budget)
            }
            // FIFO crosses each successive boundary, even if further runs
            // have already been logically hidden.
            CleanupPhase::Following => self.prune_following_step(
                run_id.checked_add(1).expect("Following boundary exhausted"),
                &mut job.cursor.following_after,
                budget,
            ),
            CleanupPhase::Card => remove_first(&mut self.cards, run_id..=run_id, budget),
            CleanupPhase::Events | CleanupPhase::CycleBalances | CleanupPhase::Done => {
                unreachable!("Cleanup phase is not a run table")
            }
        }
    }
}

pub(in crate::model) fn remove_first<K, V>(
    table: &mut StableBTreeMap<K, V, VM>,
    range: impl RangeBounds<K>,
    budget: &mut CleanupBudget,
) -> CleanupStep
where
    K: Storable + Ord + Clone,
    V: Storable,
{
    let Some((key, bytes)) = table.range(range).next().map(|entry| {
        let key = entry.key().clone();
        let bytes = key.to_bytes().len() + entry.value().to_bytes().len();
        (key, bytes as u64)
    }) else {
        return CleanupStep::NextPhase;
    };
    if !budget.consume(1, bytes) {
        return CleanupStep::OutOfBudget;
    }
    table.remove(&key);
    CleanupStep::Worked
}

fn remove_history_position(
    table: &mut StableBTreeMap<u64, RunId, VM>,
    position: u64,
    run_id: RunId,
    budget: &mut CleanupBudget,
) -> CleanupStep {
    let Some(owner) = table.get(&position) else {
        return CleanupStep::NextPhase;
    };
    assert_eq!(owner, run_id, "Cleanup history position belongs to another run");
    let bytes = position.to_bytes().len() + owner.to_bytes().len();
    if !budget.consume(1, bytes as u64) {
        return CleanupStep::OutOfBudget;
    }
    table.remove(&position);
    CleanupStep::Worked
}
