use contract_canister_api::{
    get_storage_events::StorageEvent,
    types::events::{
        EventEntryRef, RefreshDecisionEntry, RefreshDecisionFact, RequestOrigin, VoteDecisionEntry,
        VoteDecisionFact,
    },
};

use super::{
    CBor, PreparedRefreshDecision, PreparedVoteDecision, RequiredFactKind, RunUpdate, Storable,
};
use crate::model::run_data::{
    RefreshDecisionOutcome, RequestKind, RunPosition, VoteDecision, WorkExecution,
};

const MAX_DECISIONS_PER_EVENT: usize = 8;
const MAX_DECISION_GROUP_BYTES: usize = 32 * 1024;

pub fn decision_entry_size<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(
    entry: &T,
) -> usize {
    CBor(entry.clone()).to_bytes().len()
}

fn for_each_decision_group<T, E: serde::Serialize + serde::de::DeserializeOwned + Clone>(
    decisions: Vec<(T, E)>,
    mut apply: impl FnMut(Vec<(T, E)>),
) {
    let mut group = Vec::new();
    let mut bytes = 0;
    for item in decisions {
        let size = decision_entry_size(&item.1);
        if !group.is_empty()
            && (group.len() == MAX_DECISIONS_PER_EVENT || bytes + size > MAX_DECISION_GROUP_BYTES)
        {
            apply(std::mem::take(&mut group));
            bytes = 0;
        }
        bytes += size;
        group.push(item);
    }
    if !group.is_empty() {
        apply(group);
    }
}

impl RunUpdate<'_> {
    pub fn save_vote_decisions(
        &mut self,
        decisions: Vec<(PreparedVoteDecision, VoteDecisionEntry)>,
        after_ballot: Option<(u64, u64)>,
    ) {
        let run_id = self.card.identity.id;
        if decisions.is_empty() {
            self.journal.mark_service_checkpoint();
        }
        for_each_decision_group(decisions, |group| {
            // Bind the request to the exact entry before persisting the address.
            let entries = group.iter().map(|(prepared, entry)| {
                assert_eq!(prepared.ballot.connect_event_id, Some(entry.connect_event_id), "Ballot admission does not match its decision");
                if let Some(request) = &prepared.request {
                    assert!(matches!(&request.kind, RequestKind::RegisterVote {
                        neuron_id, proposal_id, vote, deadline_timestamp_seconds,
                    } if *neuron_id == entry.neuron_id && *proposal_id == entry.proposal_id
                        && *vote == entry.fallback && *deadline_timestamp_seconds == entry.deadline_timestamp_seconds),
                        "Vote request does not match its decision");
                    assert!(matches!((&prepared.ballot.decision, &entry.outcome),
                        (Some(decision), VoteDecisionFact::RegisterVote {request_id, attempt: 1})
                        if matches!(&decision.outcome, VoteDecision::Required {request_id: id} if id == request_id)),
                        "Vote entry does not address its first request attempt");
                }
                entry.clone()
            }).collect();
            let obligation = self.journal.require(RequiredFactKind::VoteDecisions);
            let event_id = self.journal.record(
                obligation,
                StorageEvent::VoteDecisionsPrepared { run_id, entries },
            );
            for (index, (mut prepared, decision)) in group.into_iter().enumerate() {
                if matches!(decision.outcome, VoteDecisionFact::OutsideFallbackWindow) {
                    let voting = &mut self.card.voting;
                    if decision.proposal_conflict {
                        voting.uncertain_voting_deadline = true;
                    } else if let Some(deadline) = decision.deadline_timestamp_seconds {
                        voting.next_voting_deadline_seconds = Some(
                            voting.next_voting_deadline_seconds.map_or(deadline, |current| current.min(deadline)),
                        );
                    }
                }
                if let Some(request) = &mut prepared.request {
                    request.events.origin = Some(RequestOrigin::VoteDecision {
                        entry: EventEntryRef {
                            event_id,
                            entry_index: index as u64,
                        },
                        connect_event_id: decision.connect_event_id,
                    });
                }
                self.save_vote_decision(prepared);
            }
        });
        let work = self
            .card
            .work
            .as_mut()
            .expect("Vote preparation has no work");
        work.position = RunPosition::PrepareActions { after_ballot };
        work.execution = WorkExecution::Running;
    }
    pub fn save_refresh_decisions(
        &mut self,
        decisions: Vec<(PreparedRefreshDecision, RefreshDecisionEntry)>,
        after_neuron: Option<u64>,
    ) {
        let run_id = self.card.identity.id;
        if decisions.is_empty() {
            self.journal.mark_service_checkpoint();
        }
        for_each_decision_group(decisions, |group| {
            let entries = group.iter().map(|(prepared, entry)| {
                if let Some(request) = &prepared.request {
                    assert!(matches!(&request.kind, RequestKind::RefreshVotingPower {neuron_id}
                        if *neuron_id == entry.neuron_id), "Refresh request does not match its decision");
                    assert!(matches!((&prepared.neuron.refresh_decision, &entry.outcome),
                        (Some(decision), RefreshDecisionFact::RefreshVotingPower {request_id, attempt: 1})
                        if matches!(&decision.outcome, RefreshDecisionOutcome::Required {request_id: id} if id == request_id)),
                        "Refresh entry does not address its first request attempt");
                }
                entry.clone()
            }).collect();
            let obligation = self.journal.require(RequiredFactKind::RefreshDecisions);
            let event_id = self.journal.record(
                obligation,
                StorageEvent::RefreshDecisionsPrepared { run_id, entries },
            );
            for (index, (mut prepared, decision)) in group.into_iter().enumerate() {
                if let Some(request) = &mut prepared.request {
                    request.events.origin = Some(RequestOrigin::RefreshDecision {
                        entry: EventEntryRef {
                            event_id,
                            entry_index: index as u64,
                        },
                        connect_event_id: decision.connect_event_id,
                    });
                }
                self.save_refresh_decision(prepared);
            }
        });
        let work = self
            .card
            .work
            .as_mut()
            .expect("Refresh preparation has no work");
        work.position = RunPosition::PrepareRefresh { after_neuron };
        work.execution = WorkExecution::Running;
    }
}
