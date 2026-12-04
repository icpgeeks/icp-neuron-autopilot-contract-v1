use super::*;
use contract_canister_api::types::storage::RunOrigin;
use NeuronSelectionAction::{Block, Connect, Disconnect, Unblock};
use NeuronSelectionList::{Blocked, Connected};

const NOW: u64 = 100;

fn owner() -> Principal {
    Principal::from_slice(&[1])
}

fn activated() -> ContractModel {
    let mut model = ContractModel::open();
    model.activate(owner(), NOW, &crate::test_environment::settings_with_first_run_delay(100));
    model
}

fn version(model: &ContractModel) -> u64 {
    model.get_activated_storage().unwrap().selection_version
}

fn change(
    model: &mut ContractModel,
    id: u64,
    action: NeuronSelectionAction,
    version: u64,
) -> Result<(), ChangeNeuronSelectionError> {
    model.change_neuron_selection(
        owner(),
        NOW,
        ChangeNeuronSelectionArgs {
            neuron_id: id,
            selection_version: version,
        },
        action,
    )
}

fn page(model: &ContractModel, list: NeuronSelectionList, start: u64) -> NeuronSelectionPage {
    model
        .neuron_selection_page(owner(), GetNeuronIdsArgs { list, start })
        .unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct SelectionSnapshot {
    connected: Vec<(u64, EventId)>,
    blocked: Vec<u64>,
    version: u64,
    event_count: u64,
}

fn snapshot(model: &ContractModel) -> SelectionSnapshot {
    SelectionSnapshot {
        connected: model
            .connected
            .iter()
            .map(|entry| (*entry.key(), entry.value()))
            .collect(),
        blocked: model.blocked.keys().collect(),
        version: version(model),
        event_count: model.events_len(),
    }
}

#[test]
fn saved_neurons_must_return_to_unselected_before_switching_lists() {
    let mut model = activated();
    change(&mut model, 42, Connect, 0).unwrap();
    assert_eq!(page(&model, Connected, 0).neuron_ids, [42]);
    let before = snapshot(&model);
    assert!(matches!(
        change(&mut model, 42, Block, before.version),
        Err(ChangeNeuronSelectionError::InvalidTransition)
    ));
    assert_eq!(snapshot(&model), before);

    change(&mut model, 42, Disconnect, before.version).unwrap();
    assert!(!model.is_saved_neuron(42));
    let latest = version(&model);
    change(&mut model, 42, Block, latest).unwrap();
    assert_eq!(page(&model, Blocked, 0).neuron_ids, [42]);
    let before = snapshot(&model);
    assert!(matches!(
        change(&mut model, 42, Connect, before.version),
        Err(ChangeNeuronSelectionError::InvalidTransition)
    ));
    assert_eq!(snapshot(&model), before);
    change(&mut model, 42, Unblock, before.version).unwrap();
    assert!(!model.is_saved_neuron(42));
}

#[test]
fn bulk_connect_deduplicates_before_applying_the_limit_and_links_each_neuron_to_its_event() {
    let mut model = activated();
    let first = model.events_len();
    model
        .change_neuron_selection_all(
            owner(),
            NOW,
            0,
            BulkNeuronSelection::Connect(vec![3, 1, 2, 3]),
            3,
        )
        .unwrap();
    assert_eq!(model.events_len(), first + 3);
    assert_eq!(page(&model, Connected, 0).neuron_ids, [1, 2, 3]);
    for (event_id, id) in [(first, 1), (first + 1, 2), (first + 2, 3)] {
        assert_eq!(model.neuron_connect_event(id), Some(event_id));
        assert!(matches!(model.get_event(event_id).unwrap().event,
            StorageEvent::NeuronSelectionChanged {neuron_id, action: Connect} if neuron_id == id));
    }
    assert_eq!(version(&model), first + 2);
}

#[test]
fn an_invalid_later_id_rejects_the_entire_bulk_connect() {
    let mut model = activated();
    change(&mut model, 3, Block, 0).unwrap();
    let before = snapshot(&model);
    let result = model.change_neuron_selection_all(
        owner(),
        NOW,
        before.version,
        BulkNeuronSelection::Connect(vec![1, 2, 3]),
        3,
    );
    assert!(matches!(
        result,
        Err(BulkNeuronSelectionError::InvalidTransition)
    ));
    assert_eq!(snapshot(&model), before);
}

#[test]
fn empty_selection_and_too_many_distinct_ids_reject_without_writing() {
    let mut model = activated();
    let before = snapshot(&model);
    for command in [
        BulkNeuronSelection::Connect(vec![]),
        BulkNeuronSelection::Disconnect,
        BulkNeuronSelection::Unblock,
    ] {
        assert!(matches!(
            model.change_neuron_selection_all(owner(), NOW, before.version, command, 2),
            Err(BulkNeuronSelectionError::InvalidTransition)
        ));
        assert_eq!(snapshot(&model), before);
    }
    let oversized = BulkNeuronSelection::Connect(vec![9, 7, 8, 9]);
    assert!(matches!(
        model.change_neuron_selection_all(owner(), NOW, before.version, oversized, 2),
        Err(BulkNeuronSelectionError::TooManyNeurons { count: 3, limit: 2 })
    ));
    assert_eq!(snapshot(&model), before);
}

#[test]
fn bulk_removals_only_clear_the_selected_list() {
    let mut model = activated();
    model
        .change_neuron_selection_all(owner(), NOW, 0, BulkNeuronSelection::Connect(vec![1, 3]), 2)
        .unwrap();
    let latest = version(&model);
    change(&mut model, 2, Block, latest).unwrap();
    let latest = version(&model);
    model
        .change_neuron_selection_all(owner(), NOW, latest, BulkNeuronSelection::Disconnect, 2)
        .unwrap();
    assert!(page(&model, Connected, 0).neuron_ids.is_empty());
    assert_eq!(page(&model, Blocked, 0).neuron_ids, [2]);

    let latest = version(&model);
    change(&mut model, 1, Connect, latest).unwrap();
    let latest = version(&model);
    model
        .change_neuron_selection_all(owner(), NOW, latest, BulkNeuronSelection::Unblock, 2)
        .unwrap();
    assert_eq!(page(&model, Connected, 0).neuron_ids, [1]);
    assert!(page(&model, Blocked, 0).neuron_ids.is_empty());
}

#[test]
fn stale_version_after_reconnect_preserves_the_new_membership_and_event_reference() {
    let mut model = activated();
    change(&mut model, 42, Connect, 0).unwrap();
    let original = version(&model);
    change(&mut model, 42, Disconnect, original).unwrap();
    let disconnected = version(&model);
    change(&mut model, 42, Connect, disconnected).unwrap();
    let newest = version(&model);
    assert_ne!(newest, original);
    let before = snapshot(&model);
    assert!(matches!(
        change(&mut model, 42, Disconnect, original),
        Err(ChangeNeuronSelectionError::StaleSelectionVersion)
    ));
    assert!(matches!(
        model.change_neuron_selection_all(
            owner(),
            NOW,
            original,
            BulkNeuronSelection::Disconnect,
            1
        ),
        Err(BulkNeuronSelectionError::StaleSelectionVersion)
    ));
    assert_eq!(snapshot(&model), before);
    assert_eq!(model.neuron_connect_event(42), Some(newest));
}

#[test]
fn an_active_run_refuses_single_and_bulk_selection_changes() {
    let mut model = activated();
    change(&mut model, 42, Connect, 0).unwrap();
    let latest = version(&model);
    change(&mut model, 43, Block, latest).unwrap();
    let env = crate::components::factory::create_environment(Vec::new());
    model
        .begin_run(NOW, RunOrigin::Manual, &env.settings)
        .unwrap();
    let before = snapshot(&model);
    for (id, action) in [(44, Connect), (44, Block), (42, Disconnect), (43, Unblock)] {
        assert!(matches!(
            change(&mut model, id, action, before.version),
            Err(ChangeNeuronSelectionError::AlreadyRunning)
        ));
    }
    for command in [
        BulkNeuronSelection::Connect(vec![44]),
        BulkNeuronSelection::Disconnect,
        BulkNeuronSelection::Unblock,
    ] {
        assert!(matches!(
            model.change_neuron_selection_all(owner(), NOW, before.version, command, 2),
            Err(BulkNeuronSelectionError::AlreadyRunning)
        ));
    }
    assert_eq!(snapshot(&model), before);
}

#[test]
fn saved_neuron_pages_use_stable_numeric_order_and_one_selection_version() {
    let mut model = activated();
    model
        .change_neuron_selection_all(
            owner(),
            NOW,
            0,
            BulkNeuronSelection::Connect((1..=23).rev().collect()),
            23,
        )
        .unwrap();
    let latest = version(&model);
    change(&mut model, 24, Block, latest).unwrap();
    let latest = version(&model);
    let first = page(&model, Connected, 0);
    let last = page(&model, Connected, 20);
    let past_end = page(&model, Connected, u64::MAX);
    assert_eq!(first.neuron_ids, (1..=20).collect::<Vec<_>>());
    assert_eq!(last.neuron_ids, [21, 22, 23]);
    assert!(past_end.neuron_ids.is_empty());
    for result in [first, last, past_end] {
        assert_eq!((result.total_count, result.selection_version), (23, latest));
    }
    assert_eq!(page(&model, Blocked, 0).selection_version, latest);
}
