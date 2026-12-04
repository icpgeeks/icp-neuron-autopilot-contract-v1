use candid::Principal;
use contract_canister_api::{
    find_neurons::*,
    types::neuron::{NeuronPageCursor, NeuronPageErrorKind},
};
use ic_cdk_macros::update;

use crate::{components::governance, get_env, mutate_state, read_state};

fn selection_version(caller: Principal, expected: Option<u64>) -> Result<u64, FindNeuronsError> {
    read_state(|state| {
        let version = state
            .get_model()
            .authorized_storage(caller)?
            .selection_version;
        if expected.is_some_and(|expected| expected != version) {
            return Err(FindNeuronsError::StaleSelectionVersion);
        }
        Ok(version)
    })
}

#[update]
async fn find_neurons(args: Args) -> Response {
    let env = get_env();
    let caller = env.ic.get_caller();
    let version = selection_version(caller, args.selection_version)?;
    if args.cursor.is_some() != args.selection_version.is_some() {
        return Err(governance::page_error(
            &env.settings,
            NeuronPageErrorKind::InvalidPage,
            "A continuation requires both cursor and selection version".into(),
            None,
        )
        .into());
    }
    let cursor = args.cursor.unwrap_or(NeuronPageCursor {
        page_number: 0,
        page_size: env.settings.neurons_page_size,
    });
    // A size-limit retry can yield more than once in a single update.
    let result = governance::load_neuron_page(&env.settings, cursor, || {
        selection_version(caller, Some(version)).map(|_| ())
    })
    .await;
    let now = env.time.get_current_unix_epoch_time_millis();
    let (cursor, response) = result.inspect_err(|error| {
        if let FindNeuronsError::LoadFailed(failure) = error {
            if matches!(failure.kind, NeuronPageErrorKind::InsufficientCycles) {
                mutate_state(|state| {
                    state
                        .get_model()
                        .record_cycles_shortage(now, "list_neurons", None)
                });
            }
        }
    })?;

    // Compute the continuation from the original NNS page, before excluding saved IDs.
    let mut page = governance::normalize_neuron_page(&env.settings, cursor, response, now);
    if let Some(error) = page.continuation_error {
        return Err(error.into());
    }
    let canister = env.ic.get_canister();
    read_state(|state| {
        let model = state.get_model();
        if page
            .issues
            .iter()
            .any(|issue| issue.issue.neuron_id.is_none())
            || page
                .public_only_ids
                .iter()
                .any(|id| !model.is_saved_neuron(*id))
        {
            return Err(governance::page_error(
                &env.settings,
                NeuronPageErrorKind::IncompleteResponse,
                "Governance returned an incomplete discovery page".into(),
                None,
            )
            .into());
        }
        page.neurons.retain(|neuron| {
            (neuron.controller == Some(canister) || neuron.hot_keys.contains(&canister))
                && !model.is_saved_neuron(neuron.id)
        });
        Ok(FoundNeuronPage {
            neurons: page.neurons,
            next_cursor: page.next_cursor,
            selection_version: version,
        })
    })
}
