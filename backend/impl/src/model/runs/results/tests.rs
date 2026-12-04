use super::*;
use crate::{components, model::ContractModel};
use candid::Principal;
use contract_canister_api::types::storage::RunOrigin;

fn active_card() -> RunCard {
    let mut model = ContractModel::open();
    model.activate(Principal::from_slice(&[1]), 1, &crate::test_environment::settings_with_first_run_delay(99));
    let env = components::factory::create_environment(Vec::new());
    model
        .begin_run(10, RunOrigin::Manual, &env.settings)
        .unwrap();
    model.get_active_run().unwrap()
}

fn loaded_card() -> RunCard {
    let mut card = active_card();
    card.counts.connected_count = 1;
    card.counts.connected_ballots = 1;
    card.proposals = LoadResult::Complete;
    card.neurons = LoadResult::Complete;
    card.voting_power_rules = VotingPowerRules::Loaded {
        fetched_at: 10,
        source_attempt: (1, 1),
        start_reducing_after_seconds: 600,
    };
    card
}

fn progress(outcome: RunPartOutcome) -> PartProgress {
    let (succeeded, failed, unknown) = match outcome {
        RunPartOutcome::Success => (1, 0, 0),
        RunPartOutcome::PartialSuccess => (1, 0, 1),
        RunPartOutcome::Failed => (0, 1, 0),
    };
    PartProgress {
        preparation_complete: true,
        required: succeeded + failed + unknown,
        processed: succeeded + failed + unknown,
        succeeded,
        failed,
        unknown,
        ..Default::default()
    }
}

#[test]
fn final_status_accounts_for_both_voting_and_refresh() {
    use RunPartOutcome::{Failed, PartialSuccess, Success};
    let active = loaded_card();
    let cases = [
        (Success, Success, Success),
        (Success, PartialSuccess, PartialSuccess),
        (Success, Failed, PartialSuccess),
        (PartialSuccess, Success, PartialSuccess),
        (PartialSuccess, PartialSuccess, PartialSuccess),
        (PartialSuccess, Failed, PartialSuccess),
        (Failed, Success, PartialSuccess),
        (Failed, PartialSuccess, PartialSuccess),
        (Failed, Failed, Failed),
    ];
    for (voting, refresh, expected) in cases {
        let mut card = active.clone();
        card.voting = progress(voting);
        card.refresh = progress(refresh);
        let result = card.finish_result(20, None, None);
        assert_eq!((result.voting, result.refresh), (voting, refresh));
        let outcome = match result.outcome {
            RunOutcome::Success => Success,
            RunOutcome::PartialSuccess => PartialSuccess,
            RunOutcome::Failed(_) => Failed,
        };
        assert_eq!(outcome, expected, "voting={voting:?} refresh={refresh:?}");
    }
}

#[test]
fn empty_connected_selection_confirms_no_actions_even_with_incomplete_inputs() {
    let mut card = active_card();
    card.proposals = LoadResult::Incomplete { issue_id: 1 };
    card.neurons = LoadResult::Incomplete { issue_id: 2 };
    let result = card.finish_result(20, None, None);
    assert!(matches!(result.outcome, RunOutcome::Success));
    assert_eq!(result.voting, RunPartOutcome::Success);
    assert_eq!(result.refresh, RunPartOutcome::Success);
    assert!(card.voting.no_actions_required && card.refresh.no_actions_required);
}

#[test]
fn useful_actions_with_incomplete_inputs_produce_partial_results() {
    let mut card = loaded_card();
    card.voting = progress(RunPartOutcome::Success);
    card.refresh = progress(RunPartOutcome::Success);
    card.proposals = LoadResult::Incomplete { issue_id: 1 };
    card.neurons = LoadResult::Incomplete { issue_id: 2 };
    let result = card.finish_result(20, None, None);
    assert_eq!(result.voting, RunPartOutcome::PartialSuccess);
    assert_eq!(result.refresh, RunPartOutcome::PartialSuccess);
    assert!(matches!(result.outcome, RunOutcome::PartialSuccess));
    assert!(!card.voting.no_actions_required && !card.refresh.no_actions_required);
}

#[test]
fn run_without_useful_actions_preserves_the_processor_error() {
    let mut card = loaded_card();
    card.voting = progress(RunPartOutcome::Failed);
    card.refresh = progress(RunPartOutcome::Failed);
    let issue = LoadIssue {
        time: 19,
        message: "processor interrupted".to_owned(),
        truncated: false,
    };
    let result = card.finish_result(20, None, Some(issue));
    assert!(
        matches!(result.outcome, RunOutcome::Failed(ProcessingError { time: 19, message }) if message == "processor interrupted")
    );
}
