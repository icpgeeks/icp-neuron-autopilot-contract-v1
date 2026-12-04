use contract_canister_api::types::report::*;

use super::RunsStorage;
use crate::model::run_data::*;

fn source((request_id, attempt): (u64, u64)) -> ReportSource {
    ReportSource {
        request_id,
        attempt,
    }
}

impl RunsStorage {
    pub fn report_summary(&self, card: &RunCard) -> Option<RunReportSummary> {
        let finished = card.finished.as_ref()?;
        let run = card.finished_snapshot(
            self.load_results(card),
            self.action_results(card),
            self.processing_error(card),
        )?;
        Some(RunReportSummary {
            run,
            last_step: finished.last_step.clone(),
            fallback_window_millis: card.fallback_window_millis,
            refresh_window_permyriad: card.refresh_window_permyriad,
            voting_preparation_complete: card.voting.preparation_complete,
            refresh_preparation_complete: card.refresh.preparation_complete,
            voting_power_rules: match &card.voting_power_rules {
                VotingPowerRules::NotLoaded | VotingPowerRules::Loading => {
                    ReportVotingPowerRules::NotLoaded
                }
                VotingPowerRules::NotRequired => ReportVotingPowerRules::NotRequired,
                VotingPowerRules::Unavailable { issue_id } => ReportVotingPowerRules::Unavailable {
                    issue_id: *issue_id,
                },
                VotingPowerRules::Loaded {
                    fetched_at,
                    source_attempt,
                    start_reducing_after_seconds,
                } => ReportVotingPowerRules::Loaded {
                    fetched_at: *fetched_at,
                    source: source(*source_attempt),
                    start_reducing_after_seconds: *start_reducing_after_seconds,
                },
            },
            counts: card.counts.snapshot(),
        })
    }
}

impl NeuronRecord {
    pub fn report(self, id: u64) -> ReportNeuron {
        let has_direct_authority = self
            .refresh_decision
            .as_ref()
            .and_then(|decision| decision.has_direct_authority);
        ReportNeuron {
            id,
            found_in_neuron_page: self.found_in_neuron_page,
            found_in_ballot: self.found_in_ballot,
            first_seen_at: self.first_seen_at,
            first_source: self.first_source_attempt.map(source),
            full: self.full.map(|data| ReportNeuronData {
                fetched_at: data.fetched_at,
                source: source(data.source_attempt),
                controller: data.controller,
                canister_is_hotkey: data.canister_is_hotkey,
                voting_power_refreshed_timestamp_seconds: data
                    .voting_power_refreshed_timestamp_seconds,
            }),
            successful_vote_request: self.successful_vote_request,
            permission_lost_issue: self.permission_lost_issue,
            has_direct_authority,
            action_result: None,
            refresh_decision: self
                .refresh_decision
                .map(|decision| {
                    let time = decision.time;
                    match decision.outcome {
                        RefreshDecisionOutcome::Required { request_id } => {
                            ReportDecision::Required { time, request_id }
                        }
                        RefreshDecisionOutcome::NotApplicable => {
                            ReportDecision::NotApplicable { time }
                        }
                        RefreshDecisionOutcome::NotRequired(reason) => {
                            ReportDecision::NotRequired {
                                time,
                                reason: match reason {
                                    RefreshSkipReason::OutsideRefreshWindow => {
                                        ReportSkipReason::OutsideRefreshWindow
                                    }
                                },
                            }
                        }
                        RefreshDecisionOutcome::Unavailable(reason) => {
                            ReportDecision::Unavailable {
                                time,
                                reason: match reason {
                                    RefreshDataIssue::MissingFullRecord => {
                                        ReportUnavailableReason::MissingFullRecord
                                    }
                                    RefreshDataIssue::InvalidRefreshTimestamp => {
                                        ReportUnavailableReason::InvalidRefreshTimestamp
                                    }
                                    RefreshDataIssue::NoDirectAuthority => {
                                        ReportUnavailableReason::NoDirectAuthority
                                    }
                                    RefreshDataIssue::PermissionLost { issue_id } => {
                                        ReportUnavailableReason::PermissionLost { issue_id }
                                    }
                                },
                            }
                        }
                    }
                })
                .unwrap_or(ReportDecision::NotChecked),
        }
    }
}

impl ProposalRecord {
    pub fn report(self, id: u64) -> ReportProposal {
        ReportProposal {
            id,
            fetched_at: self.fetched_at,
            source: source(self.source_attempt),
            title: self.title,
            deadline_timestamp_seconds: self.deadline_timestamp_seconds,
            reward_status: self.reward_status,
            status: self.status,
            usable: self.usable,
        }
    }
}

impl BallotRecord {
    pub fn report(self, proposal_id: u64, neuron_id: u64) -> ReportBallot {
        ReportBallot {
            proposal_id,
            neuron_id,
            fetched_at: self.fetched_at,
            source: source(self.source_attempt),
            vote: self.vote,
            voting_power: self.voting_power,
            usable: self.usable,
            has_conflict: self.has_conflict,
            known_vote: self.known_vote(),
            known_voting_power: self.known_weight(),
            action_result: None,
            decision: self
                .decision
                .map(|decision| {
                    let time = decision.time;
                    match decision.outcome {
                        VoteDecision::Required { request_id } => {
                            ReportDecision::Required { time, request_id }
                        }
                        VoteDecision::NotRequired(reason) => ReportDecision::NotRequired {
                            time,
                            reason: match reason {
                                VoteSkipReason::AlreadyVoted => ReportSkipReason::AlreadyVoted,
                                VoteSkipReason::ZeroVotingPower => {
                                    ReportSkipReason::ZeroVotingPower
                                }
                                VoteSkipReason::DeadlinePassed => ReportSkipReason::DeadlinePassed,
                                VoteSkipReason::OutsideFallbackWindow => {
                                    ReportSkipReason::OutsideFallbackWindow
                                }
                            },
                        },
                        VoteDecision::Unavailable(reason) => ReportDecision::Unavailable {
                            time,
                            reason: match reason {
                                VoteDataIssue::MissingProposal => {
                                    ReportUnavailableReason::MissingProposal
                                }
                                VoteDataIssue::InvalidProposal => {
                                    ReportUnavailableReason::InvalidProposal
                                }
                            },
                        },
                    }
                })
                .unwrap_or(ReportDecision::NotChecked),
        }
    }
}

impl RequestRecord {
    pub fn report(self, id: u64) -> ReportRequest {
        let (phase, outcome) = match self.state {
            RequestState::Prepared => (
                ReportRequestPhase::Prepared,
                ReportRequestOutcome::NotCompleted,
            ),
            RequestState::AwaitingReply { attempt } => (
                ReportRequestPhase::AwaitingReply { attempt },
                ReportRequestOutcome::Unknown {
                    issue_id: self.uncertain_effect,
                },
            ),
            RequestState::WaitingRetry {
                next_attempt,
                retry_at,
            } => (
                ReportRequestPhase::WaitingRetry {
                    next_attempt,
                    retry_at,
                },
                self.uncertain_effect
                    .map(|issue_id| ReportRequestOutcome::Unknown {
                        issue_id: Some(issue_id),
                    })
                    .unwrap_or(ReportRequestOutcome::NotCompleted),
            ),
            RequestState::Finished {
                finished_at,
                outcome,
            } => (
                ReportRequestPhase::Finished { finished_at },
                match outcome {
                    RequestOutcome::Succeeded => ReportRequestOutcome::Succeeded,
                    RequestOutcome::Failed { issue_id } => {
                        ReportRequestOutcome::Failed { issue_id }
                    }
                    RequestOutcome::Unknown { issue_id } => ReportRequestOutcome::Unknown {
                        issue_id: Some(issue_id),
                    },
                    RequestOutcome::Skipped { reason } => ReportRequestOutcome::Skipped {
                        reason: match reason {
                            RequestSkipReason::AlreadyVoted => {
                                ReportRequestSkipReason::AlreadyVoted
                            }
                            RequestSkipReason::PermissionLost => {
                                ReportRequestSkipReason::PermissionLost
                            }
                        },
                    },
                },
            ),
        };
        ReportRequest {
            id,
            created_at: self.created_at,
            phase,
            outcome,
            last_issue: self.last_issue,
            uncertain_effect: self.uncertain_effect,
            kind: match self.kind {
                RequestKind::NeuronPage {
                    page_number,
                    page_size,
                } => ReportRequestKind::NeuronPage {
                    page_number,
                    page_size,
                },
                RequestKind::VotingPowerRules => ReportRequestKind::VotingPowerRules,
                RequestKind::ProposalPage {
                    before_proposal,
                    page_size,
                } => ReportRequestKind::ProposalPage {
                    before_proposal,
                    page_size,
                },
                RequestKind::RegisterVote {
                    neuron_id,
                    proposal_id,
                    vote,
                    deadline_timestamp_seconds,
                } => ReportRequestKind::RegisterVote {
                    neuron_id,
                    proposal_id,
                    vote,
                    deadline_timestamp_seconds,
                },
                RequestKind::RefreshVotingPower { neuron_id } => {
                    ReportRequestKind::RefreshVotingPower { neuron_id }
                }
            },
        }
    }
}

impl AttemptRecord {
    pub fn report(self, request_id: u64, attempt: u64, changes_governance: bool) -> ReportAttempt {
        let (phase, prepared_at, sent_at, finished_at, outcome, effect_unknown) = match self {
            AttemptRecord::Prepared { prepared_at } => (
                ReportAttemptPhase::Prepared,
                prepared_at,
                None,
                None,
                ReportAttemptOutcome::NotSent,
                false,
            ),
            AttemptRecord::AwaitingReply {
                prepared_at,
                sent_at,
            } => (
                ReportAttemptPhase::AwaitingReply,
                prepared_at,
                Some(sent_at),
                None,
                ReportAttemptOutcome::ReplyNotReceived,
                changes_governance,
            ),
            AttemptRecord::Finished {
                prepared_at,
                sent_at,
                finished_at,
                outcome,
                effect_unknown,
            } => (
                ReportAttemptPhase::Finished,
                prepared_at,
                sent_at,
                Some(finished_at),
                match outcome {
                    AttemptOutcome::NotSent => ReportAttemptOutcome::NotSent,
                    AttemptOutcome::Succeeded => ReportAttemptOutcome::Succeeded,
                    AttemptOutcome::SendFailed { issue_id } => {
                        ReportAttemptOutcome::SendFailed { issue_id }
                    }
                    AttemptOutcome::Rejected { issue_id } => {
                        ReportAttemptOutcome::Rejected { issue_id }
                    }
                    AttemptOutcome::DecodeFailed { issue_id } => {
                        ReportAttemptOutcome::DecodeFailed { issue_id }
                    }
                    AttemptOutcome::ResponseTooLarge { issue_id } => {
                        ReportAttemptOutcome::ResponseTooLarge { issue_id }
                    }
                    AttemptOutcome::GovernanceError { issue_id } => {
                        ReportAttemptOutcome::GovernanceError { issue_id }
                    }
                    AttemptOutcome::Unknown { issue_id } => {
                        ReportAttemptOutcome::Unknown { issue_id }
                    }
                },
                effect_unknown,
            ),
        };
        ReportAttempt {
            request_id,
            attempt,
            phase,
            prepared_at,
            sent_at,
            finished_at,
            outcome,
            effect_unknown,
        }
    }
}

impl RunIssue {
    pub fn report(self, id: u64) -> ReportIssue {
        ReportIssue {
            id,
            time: self.time,
            source: self.source_attempt.map(source),
            reject_code: self.reject_code,
            governance_error_type: self.governance_error_type,
            message: self.message,
            truncated: self.truncated,
            scope: match self.scope {
                IssueScope::Processor => ReportIssueScope::Processor,
                IssueScope::Neuron { neuron_id } | IssueScope::NeuronInput { neuron_id, .. } => {
                    ReportIssueScope::Neuron { neuron_id }
                }
                IssueScope::Proposal { proposal_id } => ReportIssueScope::Proposal { proposal_id },
                IssueScope::Ballot {
                    proposal_id,
                    neuron_id,
                } => ReportIssueScope::Ballot {
                    proposal_id,
                    neuron_id,
                },
                IssueScope::Request {
                    request_id,
                    attempt,
                } => ReportIssueScope::Request {
                    request_id,
                    attempt,
                },
            },
        }
    }
}
