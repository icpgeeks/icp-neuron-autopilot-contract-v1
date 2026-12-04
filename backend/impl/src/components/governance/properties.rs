use candid::Principal;
use common_canister_impl::components::nns::api::{
    ListNeuronsResponse, Neuron, NeuronInfo as GovernanceInfo,
};
use contract_canister_api::{
    get_neuron_properties::{NeuronProperties, NeuronPropertiesRow},
    types::{
        events::NeuronPageParameters,
        neuron::{NeuronPageError, NeuronPageErrorKind},
    },
};
use std::collections::BTreeMap;

use super::{call, following, neuron_info, neuron_information, page_error, to_page_error, Settings};

pub async fn load(
    settings: &Settings,
    ids: &[u64],
) -> Result<ListNeuronsResponse, NeuronPageError> {
    let request = NeuronPageParameters {
        neuron_ids: ids.to_vec(),
        include_neurons_readable_by_caller: false,
        include_empty_neurons_readable_by_caller: Some(false),
        include_public_neurons_in_full_neurons: Some(false),
        neuron_subaccounts: None,
        page_number: Some(0),
        page_size: Some(ids.len() as u64),
    };
    let args = candid::encode_one(request).map_err(|error| {
        page_error(
            settings,
            NeuronPageErrorKind::InvalidPage,
            error.to_string(),
            None,
        )
    })?;
    call::execute(settings, "list_neurons", &args)
        .await
        .map_err(to_page_error)
}

#[derive(Default)]
struct ObservedNeuron {
    full: Option<Neuron>,
    info: Option<GovernanceInfo>,
    duplicate: bool,
}

pub fn classify(
    settings: &Settings,
    ids: &[u64],
    response: ListNeuronsResponse,
    canister: Principal,
    fetched_at: u64,
) -> Vec<NeuronPropertiesRow> {
    let mut by_id: BTreeMap<_, _> = ids
        .iter()
        .map(|&id| (id, ObservedNeuron::default()))
        .collect();
    // Only a complete explicit-ID response can prove lack of direct access from info alone.
    let mut complete = response.total_pages_available == Some(1);
    for neuron in response.full_neurons {
        if let Some(row) = neuron.id.as_ref().and_then(|id| by_id.get_mut(&id.id)) {
            row.duplicate |= row.full.replace(neuron).is_some();
        } else {
            complete = false;
        }
    }
    for (id, info) in response.neuron_infos {
        if let Some(row) = by_id.get_mut(&id) {
            row.duplicate |= row.info.replace(info).is_some();
        } else {
            complete = false;
        }
    }

    let failed = |message: &str| {
        NeuronProperties::ReadFailed(page_error(
            settings,
            NeuronPageErrorKind::IncompleteResponse,
            message.into(),
            None,
        ))
    };
    ids.iter()
        .map(|&id| {
            let row = by_id.remove(&id).expect("Unique requested neuron ID");
            let info = row.info.map(neuron_info);
            let properties = if row.duplicate {
                failed("Governance returned duplicate records for the requested ID")
            } else if let Some(full) = row.full {
                let direct = full.controller == Some(canister) || full.hot_keys.contains(&canister);
                let has_uncovered_following_topics = following::has_uncovered_topics(&full);
                let neuron =
                    neuron_information(id, fetched_at, full, info, has_uncovered_following_topics);
                if direct {
                    NeuronProperties::Available(neuron)
                } else {
                    NeuronProperties::NoDirectAccess {
                        neuron: Some(neuron),
                        info: None,
                    }
                }
            } else if complete && info.is_some() {
                NeuronProperties::NoDirectAccess { neuron: None, info }
            } else {
                failed("Governance did not return a complete result for the requested ID")
            };
            NeuronPropertiesRow {
                neuron_id: id,
                properties,
            }
        })
        .collect()
}
