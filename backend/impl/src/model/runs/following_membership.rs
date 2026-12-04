use std::ops::Bound::{Excluded, Included};

use common_canister_impl::stable_structures::CBor;
use contract_canister_api::types::storage::RunId;
use ic_stable_structures::Storable;
use serde::{Deserialize, Serialize};

use crate::model::cleanup::{CleanupBudget, CleanupStep};

use super::RunsStorage;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) enum Membership {
    Connected { next: Option<u64> },
    Disconnected,
}

impl RunsStorage {
    // Changes are forbidden during a run. Each edit therefore takes effect at the next run ID.
    // Only the edited member and its predecessor can change successors in the sorted list.
    pub(in crate::model) fn change_following_membership(
        &mut self,
        id: u64,
        previous: Option<u64>,
        next: Option<u64>,
        connecting: bool,
    ) {
        let run = self.next_run_id();
        if let Some(previous) = previous {
            self.set_membership(
                previous,
                run,
                Membership::Connected {
                    next: if connecting { Some(id) } else { next },
                },
            );
        }
        let membership = if connecting {
            Membership::Connected { next }
        } else {
            Membership::Disconnected
        };
        self.set_membership(id, run, membership);
    }

    fn set_membership(&mut self, id: u64, run: RunId, membership: Membership) {
        // Coalesce edits between runs. A Connect followed by Disconnect before any run
        // must not leave an entry for an ID that never belonged to a report.
        let previous = self
            .following_membership
            .range((id, 0)..(id, run))
            .next_back()
            .map_or(Membership::Disconnected, |entry| entry.value().0);
        if membership == previous {
            self.remove_membership(id, run);
        } else {
            let old_membership = self
                .following_membership
                .insert((id, run), CBor(membership));
            let old_index = self.following_by_run.insert((run, id), ());
            assert_eq!(
                old_membership.is_some(),
                old_index.is_some(),
                "Following indexes do not match",
            );
        }
    }

    fn remove_membership(&mut self, id: u64, run: RunId) {
        let membership = self.following_membership.remove(&(id, run));
        let index = self.following_by_run.remove(&(run, id));
        assert_eq!(
            membership.is_some(),
            index.is_some(),
            "Following indexes do not match",
        );
    }

    pub(in crate::model) fn prune_following_step(
        &mut self,
        boundary: RunId,
        after: &mut Option<u64>,
        budget: &mut CleanupBudget,
    ) -> CleanupStep {
        let start = match *after {
            Some(id) => Excluded((boundary, id)),
            None => Included((boundary, 0)),
        };
        let end = Included((boundary, u64::MAX));
        let Some((_, id)) = self.following_by_run.keys_range((start, end)).next() else {
            return CleanupStep::NextPhase;
        };

        // A transition at the boundary supersedes every earlier one for this
        // neuron. Keep the cursor on the neuron until all those rows are gone.
        let earlier = self
            .following_membership
            .range((id, 0)..(id, boundary))
            .next_back()
            .map(|entry| (entry.key().1, entry.value()));
        let (run, membership) = match earlier {
            Some(entry) => entry,
            None => {
                let membership = self
                    .following_membership
                    .get(&(id, boundary))
                    .expect("Missing Following transition");
                if matches!(membership.0, Membership::Connected { .. }) {
                    if !budget.consume(1, 0) {
                        return CleanupStep::OutOfBudget;
                    }
                    *after = Some(id);
                    return CleanupStep::Worked;
                }
                // With no predecessor, missing means Disconnected as well.
                (boundary, membership)
            }
        };
        let bytes = (id, run).to_bytes().len()
            + (run, id).to_bytes().len()
            + membership.to_bytes().len();
        if !budget.consume(2, bytes as u64) {
            return CleanupStep::OutOfBudget;
        }
        self.remove_membership(id, run);
        if run == boundary {
            *after = Some(id);
        }
        CleanupStep::Worked
    }

    fn membership_at(&self, id: u64, run: RunId) -> Membership {
        self.following_membership
            .range((id, 0)..=(id, run))
            .next_back()
            .map_or(Membership::Disconnected, |entry| entry.value().0)
    }

    pub(super) fn was_connected(&self, run: RunId, id: u64) -> bool {
        matches!(self.membership_at(id, run), Membership::Connected { .. })
    }

    pub(super) fn following_ids(
        &self,
        run: RunId,
        first: Option<u64>,
    ) -> impl Iterator<Item = u64> + '_ {
        std::iter::successors(first, move |&id| match self.membership_at(id, run) {
            Membership::Connected { next } => next,
            Membership::Disconnected => panic!("Missing historical Connected member"),
        })
    }
}
