use super::*;
use crate::model::runs::VotingProposal;
use contract_canister_api::types::events::EventEntryRef;

const WINDOW_MS: u64 = 100_000;
const DEADLINE_SECONDS: u64 = 1_100;
const WINDOW_START_MS: u64 = DEADLINE_SECONDS * 1_000 - WINDOW_MS;

fn vote_input() -> VoteInput {
    VoteInput {
        proposal_id: 9,
        neuron_id: 7,
        first_source: EventEntryRef {
            event_id: 0,
            entry_index: 0,
        },
        ballot: BallotRecord {
            connect_event_id: Some(0),
            fetched_at: WINDOW_START_MS,
            source_attempt: (1, 1),
            vote: 0,
            voting_power: 10,
            usable: true,
            has_conflict: false,
            unknown_vote_issue: None,
            conflict_issue: None,
            pending_unknown_vote_issue: None,
            pending_conflict_issue: None,
            decision: None,
        },
        proposal: Some(VotingProposal {
            has_conflict: false,
            conflict_issue_event_id: None,
            reward_status: wire::ACCEPT_VOTES,
            deadline_timestamp_seconds: Some(DEADLINE_SECONDS),
        }),
    }
}

#[test]
fn recorded_yes_or_no_prevents_another_vote_even_when_proposal_data_is_missing() {
    for vote in [wire::VOTE_YES, wire::VOTE_NO] {
        let mut input = vote_input();
        input.ballot.vote = vote;
        input.proposal = None;
        let result = prepare_vote(input, WINDOW_START_MS, WINDOW_MS, FallbackVote::No, 23);
        assert!(result.request.is_none());
        assert!(matches!(
            result.ballot.decision.unwrap().outcome,
            VoteDecision::NotRequired(VoteSkipReason::AlreadyVoted)
        ));
    }
}

#[test]
fn zero_voting_power_only_skips_a_vote_when_the_weight_is_known() {
    let mut input = vote_input();
    input.ballot.voting_power = 0;
    assert!(matches!(
        decide_vote(&input, WINDOW_START_MS, WINDOW_MS),
        Err(VoteDecision::NotRequired(VoteSkipReason::ZeroVotingPower))
    ));
    input.ballot.has_conflict = true;
    assert!(matches!(
        decide_vote(&input, WINDOW_START_MS, WINDOW_MS),
        Ok(Some(DEADLINE_SECONDS))
    ));
}

#[test]
fn missing_or_non_voting_proposal_makes_the_decision_unavailable() {
    let mut input = vote_input();
    input.proposal.as_mut().unwrap().reward_status = 2;
    assert!(matches!(
        decide_vote(&input, WINDOW_START_MS, WINDOW_MS),
        Err(VoteDecision::Unavailable(VoteDataIssue::InvalidProposal))
    ));
    input.proposal = None;
    assert!(matches!(
        decide_vote(&input, WINDOW_START_MS, WINDOW_MS),
        Err(VoteDecision::Unavailable(VoteDataIssue::MissingProposal))
    ));
}

#[test]
fn fallback_window_includes_its_start_and_excludes_the_deadline() {
    let input = vote_input();
    let deadline_ms = DEADLINE_SECONDS * 1_000;
    assert!(matches!(
        decide_vote(&input, WINDOW_START_MS - 1, WINDOW_MS),
        Err(VoteDecision::NotRequired(
            VoteSkipReason::OutsideFallbackWindow
        ))
    ));
    for now in [WINDOW_START_MS, deadline_ms - 1] {
        assert!(matches!(
            decide_vote(&input, now, WINDOW_MS),
            Ok(Some(DEADLINE_SECONDS))
        ));
    }
    for now in [deadline_ms, deadline_ms + 1] {
        assert!(matches!(
            decide_vote(&input, now, WINDOW_MS),
            Err(VoteDecision::NotRequired(VoteSkipReason::DeadlinePassed))
        ));
    }
}

#[test]
fn accepting_proposal_without_deadline_prepares_the_selected_vote_for_the_right_pair() {
    for direction in [FallbackVote::Yes, FallbackVote::No] {
        let mut input = vote_input();
        input.proposal.as_mut().unwrap().deadline_timestamp_seconds = None;
        let result = prepare_vote(input, WINDOW_START_MS, WINDOW_MS, direction, 23);
        assert!(matches!(
            result.ballot.decision.unwrap().outcome,
            VoteDecision::Required { request_id: 23 }
        ));
        let request = result.request.unwrap();
        assert!(matches!(request.state, RequestState::Prepared));
        assert!(matches!(request.kind, RequestKind::RegisterVote {
            neuron_id: 7, proposal_id: 9, vote, deadline_timestamp_seconds: None
        } if vote == direction));
    }
}
