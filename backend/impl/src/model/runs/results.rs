use contract_canister_api::types::storage::{
    ActionResultSummary, LoadIssue, ProcessingError, RunActionResults, RunOutcome, RunPartOutcome,
    RunPartState, RunTerminationReason,
};

use super::RunsStorage;
use crate::model::run_data::*;

impl RunsStorage {
    pub fn action_results(&self, card: &RunCard) -> RunActionResults {
        // Only compact card fields and at most two keyed issue reads are needed.
        let summary =
            |part| card.action_summary(part, |id| self.issue_snapshot(card.identity.id, id));
        RunActionResults {
            voting: summary(ActionPart::Voting),
            refresh: summary(ActionPart::Refresh),
        }
    }

    pub fn processing_error(&self, card: &RunCard) -> Option<LoadIssue> {
        card.processor_issue
            .map(|id| self.issue_snapshot(card.identity.id, id))
    }
}

impl RunCard {
    pub(crate) fn finish_result(
        &mut self,
        now: u64,
        termination_reason: Option<RunTerminationReason>,
        processing_error: Option<LoadIssue>,
    ) -> RunFinish {
        self.voting.no_actions_required = self.confirmed_no_actions(ActionPart::Voting);
        self.refresh.no_actions_required = self.confirmed_no_actions(ActionPart::Refresh);
        let voting = self.part_outcome(ActionPart::Voting);
        let refresh = self.part_outcome(ActionPart::Refresh);
        let outcome = match (voting, refresh) {
            (RunPartOutcome::Success, RunPartOutcome::Success) => RunOutcome::Success,
            (RunPartOutcome::Failed, RunPartOutcome::Failed) => {
                RunOutcome::Failed(match processing_error {
                    Some(issue) => ProcessingError {
                        time: issue.time,
                        message: issue.message,
                    },
                    None => ProcessingError {
                        time: now,
                        message: "Neither voting nor refresh produced a useful result".into(),
                    },
                })
            }
            _ => RunOutcome::PartialSuccess,
        };
        RunFinish {
            finished_at: now,
            outcome,
            voting,
            refresh,
            termination_reason,
            last_step: self.step().expect("Active run has no step"),
        }
    }

    pub(super) fn confirmed_no_actions(&self, part: ActionPart) -> bool {
        // Empty selection proves both actions unnecessary even when collection reads failed.
        if self.counts.connected_count == 0 {
            return true;
        }
        let progress = self.part(part);
        if progress.required != 0 || progress.unavailable != 0 {
            return false;
        }
        match part {
            ActionPart::Voting => {
                matches!(self.proposals, LoadResult::Complete)
                    && progress.not_required == self.counts.connected_ballots
            }
            ActionPart::Refresh => {
                matches!(self.neurons, LoadResult::Complete)
                    && matches!(self.voting_power_rules, VotingPowerRules::Loaded { .. })
                    && progress.not_required > 0
                    && progress.not_required + progress.not_applicable
                        == self.counts.connected_count
            }
        }
    }

    fn part_outcome(&self, part: ActionPart) -> RunPartOutcome {
        let progress = self.part(part);
        if progress.no_actions_required {
            return RunPartOutcome::Success;
        }
        if !progress.has_useful_result() {
            return RunPartOutcome::Failed;
        }
        let inputs_complete = match part {
            ActionPart::Voting => matches!(self.proposals, LoadResult::Complete),
            ActionPart::Refresh => {
                matches!(self.neurons, LoadResult::Complete)
                    && matches!(
                        self.voting_power_rules,
                        VotingPowerRules::Loaded { .. } | VotingPowerRules::NotRequired
                    )
            }
        };
        if inputs_complete
            && progress.preparation_complete
            && progress.processed == progress.required
            && progress.failed == 0
            && progress.unknown == 0
            && progress.unavailable == 0
            && progress.in_flight == 0
            && progress.pending_uncertain == 0
        {
            RunPartOutcome::Success
        } else {
            RunPartOutcome::PartialSuccess
        }
    }

    fn action_summary(
        &self,
        part: ActionPart,
        issue: impl Fn(u64) -> LoadIssue,
    ) -> ActionResultSummary {
        let progress = self.part(part);
        let closed_in_flight = if self.finished.is_some() {
            progress.in_flight
        } else {
            0
        };
        ActionResultSummary {
            state: self.part_state(part),
            progress: progress.action_progress(),
            not_required: progress.not_required,
            not_applicable: progress.not_applicable,
            unavailable: progress.unavailable,
            failed: progress.failed,
            unknown: progress
                .unknown
                .saturating_add(progress.pending_uncertain)
                .saturating_add(closed_in_flight),
            not_completed: progress
                .required
                .saturating_sub(progress.processed)
                .saturating_sub(progress.pending_uncertain)
                .saturating_sub(closed_in_flight),
            no_actions_required: progress.no_actions_required,
            issue: progress.issue_id.map(issue),
        }
    }

    fn part_state(&self, part: ActionPart) -> RunPartState {
        if let Some(work) = &self.work {
            return match (part, &work.position) {
                (ActionPart::Voting, RunPosition::FindProposals(_)) => RunPartState::NotStarted,
                (ActionPart::Voting, RunPosition::PrepareActions { .. }) => RunPartState::Preparing,
                (ActionPart::Voting, RunPosition::CastFallbackVotes) => RunPartState::Running,
                (ActionPart::Refresh, RunPosition::PrepareRefresh { .. }) => {
                    RunPartState::Preparing
                }
                (ActionPart::Refresh, RunPosition::RefreshVotingPower) => RunPartState::Running,
                (ActionPart::Refresh, RunPosition::SaveReport) | (ActionPart::Voting, _) => {
                    RunPartState::Finished(self.part_outcome(part))
                }
                (ActionPart::Refresh, _) => RunPartState::NotStarted,
            };
        }
        let result = self
            .finished
            .as_ref()
            .expect("A run without work must be finished");
        RunPartState::Finished(match part {
            ActionPart::Voting => result.voting,
            ActionPart::Refresh => result.refresh,
        })
    }
}

#[cfg(test)]
mod tests;
