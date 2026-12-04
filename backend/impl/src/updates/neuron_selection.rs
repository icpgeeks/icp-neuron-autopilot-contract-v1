use contract_canister_api::types::neuron_selection::{
    Args, BulkNeuronSelectionError, BulkNeuronSelectionResponse, ChangeNeuronSelectionError,
    ConnectAllArgs, NeuronSelectionAction, RemoveAllArgs, Response,
};
use ic_cdk_macros::update;

use crate::model::BulkNeuronSelection;

#[update]
fn connect_neuron(args: Args) -> Response {
    change_neuron_selection(args, NeuronSelectionAction::Connect)
}

#[update]
fn disconnect_neuron(args: Args) -> Response {
    change_neuron_selection(args, NeuronSelectionAction::Disconnect)
}

#[update]
fn block_neuron(args: Args) -> Response {
    change_neuron_selection(args, NeuronSelectionAction::Block)
}

#[update]
fn unblock_neuron(args: Args) -> Response {
    change_neuron_selection(args, NeuronSelectionAction::Unblock)
}

#[update]
fn connect_all(args: ConnectAllArgs) -> BulkNeuronSelectionResponse {
    change_neuron_selection_all(
        args.selection_version,
        BulkNeuronSelection::Connect(args.neuron_ids),
    )
}

#[update]
fn disconnect_all(args: RemoveAllArgs) -> BulkNeuronSelectionResponse {
    change_neuron_selection_all(args.selection_version, BulkNeuronSelection::Disconnect)
}

#[update]
fn unblock_all(args: RemoveAllArgs) -> BulkNeuronSelectionResponse {
    change_neuron_selection_all(args.selection_version, BulkNeuronSelection::Unblock)
}

fn change_neuron_selection(args: Args, action: NeuronSelectionAction) -> Response {
    crate::mutate_state(|state| {
        let env = state.get_env();
        let now = env.time.get_current_unix_epoch_time_millis();
        state.get_model_mut().change_neuron_selection(env.ic.get_caller(), now, args, action)?;
        state.get_model_mut().selection_changed_for_schedule(
            matches!(action, NeuronSelectionAction::Connect), now,
        );
        crate::handlers::schedule::sync_adaptive_timers(state);
        Ok::<(), ChangeNeuronSelectionError>(())
    })?;
    crate::queries::get_storage_information_query::get_storage_information_int().map_err(Into::into)
}

fn change_neuron_selection_all(
    selection_version: u64,
    selection: BulkNeuronSelection,
) -> BulkNeuronSelectionResponse {
    crate::mutate_state(|state| {
        let env = state.get_env();
        let now = env.time.get_current_unix_epoch_time_millis();
        let added = matches!(&selection, BulkNeuronSelection::Connect(_));
        state.get_model_mut().change_neuron_selection_all(
            env.ic.get_caller(), now, selection_version, selection,
            env.settings.bulk_neuron_selection_limit,
        )?;
        state.get_model_mut().selection_changed_for_schedule(added, now);
        crate::handlers::schedule::sync_adaptive_timers(state);
        Ok::<(), BulkNeuronSelectionError>(())
    })?;
    crate::queries::get_storage_information_query::get_storage_information_int().map_err(Into::into)
}
