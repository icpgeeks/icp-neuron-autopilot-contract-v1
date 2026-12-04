use super::*;
use crate::test_environment::{canister, environment};
use contract_canister_api::types::storage::{FallbackVote, RunIdentity, RunOrigin};

const NOW_MS: u64 = 1_000_000;
const REQUEST_ID: u64 = 7;
const REDUCTION_PERIOD_SECONDS: u64 = 600;
const LAST_REFRESH_SECONDS: u64 = 500;

fn card() -> RunCard {
    RunCard {
        identity: RunIdentity {
            id: 1,
            origin: RunOrigin::Manual,
            started_at: NOW_MS,
        },
        started_event_id: 0,
        first_connected_id: Some(42),
        scheduled_time: None,
        rules_event_id: None,
        fallback_vote: FallbackVote::No,
        fallback_window_millis: 86_400_000,
        refresh_window_permyriad: 1_667,
        counts: Default::default(),
        neurons: LoadResult::Complete,
        proposals: LoadResult::Complete,
        proposal_pages_completed_at: None,
        voting_power_rules: VotingPowerRules::Loaded {
            fetched_at: NOW_MS,
            source_attempt: (1, 1),
            start_reducing_after_seconds: REDUCTION_PERIOD_SECONDS,
        },
        voting: Default::default(),
        refresh: Default::default(),
        processor_issue: None,
        finished: None,
        work: None,
    }
}

fn neuron() -> NeuronRecord {
    NeuronRecord {
        connect_event_id: Some(0),
        found_in_neuron_page: true,
        found_in_ballot: false,
        first_seen_at: Some(NOW_MS),
        first_source_attempt: Some((1, 1)),
        discovery_source: None,
        full: Some(RefreshNeuronData {
            fetched_at: NOW_MS,
            source_attempt: (1, 1),
            controller: Some(canister()),
            canister_is_hotkey: false,
            voting_power_refreshed_timestamp_seconds: Some(LAST_REFRESH_SECONDS),
        }),
        successful_vote_request: None,
        permission_lost_issue: None,
        refresh_decision: None,
    }
}

fn decision(card: &RunCard, neuron: &NeuronRecord, now: u64) -> RefreshDecision {
    decide_refresh(&environment(), card, neuron, now, REQUEST_ID).unwrap()
}

#[test]
fn controller_and_hotkey_each_authorize_refresh() {
    for (controller, hotkey) in [(Some(canister()), false), (None, true)] {
        let mut neuron = neuron();
        let full = neuron.full.as_mut().unwrap();
        full.controller = controller;
        full.canister_is_hotkey = hotkey;
        let result = decision(&card(), &neuron, NOW_MS);
        assert_eq!(result.has_direct_authority, Some(true));
        assert!(matches!(
            result.outcome,
            RefreshDecisionOutcome::Required {
                request_id: REQUEST_ID
            }
        ));
    }
}

#[test]
fn successful_vote_does_not_replace_direct_refresh_authority() {
    let mut neuron = neuron();
    neuron.successful_vote_request = Some(42);
    neuron.full.as_mut().unwrap().controller = None;
    let result = decision(&card(), &neuron, NOW_MS);
    assert_eq!(result.has_direct_authority, Some(false));
    assert!(matches!(
        result.outcome,
        RefreshDecisionOutcome::Unavailable(RefreshDataIssue::NoDirectAuthority)
    ));
}

#[test]
fn refresh_becomes_required_at_the_permyriad_boundary() {
    // 16.67% of a 600-second period leaves 100,020 ms of remaining time.
    let window_start = (LAST_REFRESH_SECONDS + REDUCTION_PERIOD_SECONDS) * 1_000 - 100_020;
    let card = card();
    let neuron = neuron();
    assert!(matches!(
        decision(&card, &neuron, window_start - 1).outcome,
        RefreshDecisionOutcome::NotRequired(RefreshSkipReason::OutsideRefreshWindow)
    ));
    for now in [window_start, window_start + 1] {
        assert!(matches!(
            decision(&card, &neuron, now).outcome,
            RefreshDecisionOutcome::Required {
                request_id: REQUEST_ID
            }
        ));
    }
}

#[test]
fn missing_or_future_activity_timestamp_makes_refresh_unavailable() {
    for timestamp in [None, Some(NOW_MS / 1_000 + 1)] {
        let mut neuron = neuron();
        neuron
            .full
            .as_mut()
            .unwrap()
            .voting_power_refreshed_timestamp_seconds = timestamp;
        assert!(matches!(
            decision(&card(), &neuron, NOW_MS).outcome,
            RefreshDecisionOutcome::Unavailable(RefreshDataIssue::InvalidRefreshTimestamp)
        ));
    }
}

#[test]
fn ballot_only_neuron_has_no_refresh_record() {
    let mut neuron = neuron();
    neuron.found_in_neuron_page = false;
    neuron.found_in_ballot = true;
    neuron.full = None;
    let result = decision(&card(), &neuron, NOW_MS);
    assert_eq!(result.has_direct_authority, None);
    assert!(matches!(
        result.outcome,
        RefreshDecisionOutcome::Unavailable(RefreshDataIssue::MissingFullRecord)
    ));
}

#[test]
fn unavailable_rules_require_refresh_for_an_eligible_neuron() {
    let mut card = card();
    card.voting_power_rules = VotingPowerRules::Unavailable { issue_id: 3 };
    let mut neuron = neuron();
    neuron
        .full
        .as_mut()
        .unwrap()
        .voting_power_refreshed_timestamp_seconds = Some(NOW_MS / 1_000);
    assert!(matches!(
        decision(&card, &neuron, NOW_MS).outcome,
        RefreshDecisionOutcome::Required {
            request_id: REQUEST_ID
        }
    ));
}
