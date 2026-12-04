use common_canister_types::TimestampMillis;

use crate::model::run_data::RunCard;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunSummary {
    pub complete_read_started_at: Option<TimestampMillis>,
    pub voting_incomplete: bool,
    pub next_voting_deadline_seconds: Option<u64>,
}

impl RunSummary {
    pub fn needs_another_run(self) -> bool {
        self.complete_read_started_at.is_none() || self.voting_incomplete
    }
}

impl RunCard {
    pub(crate) fn schedule_summary(&self) -> RunSummary {
        let voting = &self.voting;
        let voting_incomplete = self.counts.connected_count != 0
            && (!voting.preparation_complete
                || voting.processed != voting.required
                || voting.failed != 0
                || voting.unknown != 0
                || voting.unavailable != 0
                || voting.in_flight != 0
                || voting.pending_uncertain != 0
                || voting.uncertain_voting_deadline);
        RunSummary {
            complete_read_started_at: self
                .proposal_pages_completed_at
                .map(|_| self.identity.started_at),
            voting_incomplete,
            next_voting_deadline_seconds: voting.next_voting_deadline_seconds,
        }
    }
}
