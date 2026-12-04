use std::collections::{BTreeMap, BTreeSet};

use candid::{CandidType, Principal, Reserved};
use common_canister_impl::components::nns::api::{BallotInfo, Followees, NeuronId, NeuronInfo};
use contract_canister_api::types::{
    events::{NeuronObservation, NeuronPageParameters, NeuronRefreshObservation},
    neuron::{
        NeuronInputProblem, NeuronPageError, NeuronPageErrorKind, NeuronPageIssue, NeuronPageIssueKind,
        NormalizedNeuronIssue,
    },
};
use serde::Deserialize;

use super::{page_error, Settings};

pub const MAX_BATCH_SIZE: u64 = 50;

pub struct ObservedNeuronPage {
    pub observations: Vec<NeuronObservation>,
    pub selected_positions: Vec<usize>,
    pub issues: Vec<NormalizedNeuronIssue>,
    pub continuation_error: Option<NeuronPageError>,
    pub total_pages_available: Option<u64>,
}

pub fn parameters(ids: Vec<u64>) -> NeuronPageParameters {
    NeuronPageParameters {
        page_number: Some(0),
        page_size: Some(ids.len() as u64),
        neuron_ids: ids,
        include_neurons_readable_by_caller: false,
        include_empty_neurons_readable_by_caller: Some(false),
        include_public_neurons_in_full_neurons: Some(false),
        neuron_subaccounts: None,
    }
}

#[derive(CandidType, Deserialize)]
pub struct Response {
    full_neurons: Vec<FullNeuron>,
    neuron_infos: Vec<(u64, NeuronInfo)>,
    total_pages_available: Option<u64>,
}

#[derive(CandidType, Deserialize)]
struct FullNeuron {
    id: Option<NeuronId>,
    controller: Option<Principal>,
    hot_keys: Vec<Principal>,
    voting_power_refreshed_timestamp_seconds: Option<u64>,
    cached_neuron_stake_e8s: u64,
    neuron_fees_e8s: u64,
    maturity_e8s_equivalent: u64,
    staked_maturity_e8s_equivalent: Option<u64>,
    maturity_disbursements_in_progress: Option<Vec<Reserved>>,
    // Candid charges substantially more for skipping these large, repeated fields.
    #[serde(rename = "recent_ballots")]
    _recent_ballots: Vec<BallotInfo>,
    #[serde(rename = "followees")]
    _followees: Vec<(i32, Followees)>,
}

impl FullNeuron {
    fn is_non_empty(&self) -> bool {
        self.cached_neuron_stake_e8s > self.neuron_fees_e8s
            || self.maturity_e8s_equivalent != 0
            || self.staked_maturity_e8s_equivalent.unwrap_or_default() != 0
            || self
                .maturity_disbursements_in_progress
                .as_ref()
                .is_some_and(|payouts| !payouts.is_empty())
    }
}

pub fn observe(
    settings: &Settings,
    ids: &[u64],
    response: Response,
    fetched_at: u64,
    canister: Principal,
) -> ObservedNeuronPage {
    use NeuronPageIssueKind::{Diagnostic, Input, InvalidRecords};

    let mut observations = Vec::new();
    let mut issues = Vec::new();
    let mut record_issue = |kind, neuron_id, message: &str| {
        issues.push(NormalizedNeuronIssue {
            kind,
            issue: NeuronPageIssue {
                neuron_id,
                message: message.to_owned(),
            },
        });
    };
    let mut full = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    for neuron in response.full_neurons {
        let id = neuron.id.as_ref().map(|id| id.id);
        let canister_is_hotkey = neuron.hot_keys.contains(&canister);
        let position = observations.len();
        observations.push(NeuronObservation {
            position: position as u64,
            neuron_id: id,
            full: Some(NeuronRefreshObservation {
                controller: neuron.controller,
                canister_is_hotkey,
                voting_power_refreshed_timestamp_seconds: neuron
                    .voting_power_refreshed_timestamp_seconds,
            }),
        });
        let Some(id) = id.filter(|id| ids.binary_search(id).is_ok()) else {
            record_issue(InvalidRecords, id, "Full neuron record has no requested ID");
            continue;
        };
        let eligible = (neuron.controller == Some(canister) || canister_is_hotkey)
            && neuron.is_non_empty();
        if full.insert(id, (position, eligible)).is_some() && duplicates.insert(id) {
            record_issue(InvalidRecords, Some(id), "Duplicate full neuron record");
        }
    }

    let mut info = BTreeSet::new();
    for (id, _) in response.neuron_infos {
        observations.push(NeuronObservation {
            position: observations.len() as u64,
            neuron_id: Some(id),
            full: None,
        });
        if ids.binary_search(&id).is_err() {
            record_issue(InvalidRecords, Some(id), "Neuron info has no requested ID");
        } else if !info.insert(id) {
            record_issue(InvalidRecords, Some(id), "Duplicate neuron info");
        }
    }

    let mut selected_positions = Vec::new();
    for (id, (position, eligible)) in full {
        // Skip empty neurons, neurons without controller or hotkey access, and duplicate records.
        if !eligible || duplicates.contains(&id) {
            continue;
        }
        if !info.contains(&id) {
            record_issue(Diagnostic, Some(id), "Neuron info is missing");
        }
        if observations[position]
            .full
            .as_ref()
            .and_then(|row| row.voting_power_refreshed_timestamp_seconds)
            .is_none_or(|time| time > fetched_at / 1000)
        {
            record_issue(
                Input(NeuronInputProblem::InvalidRefreshTimestamp),
                Some(id),
                "Voting power refresh timestamp is missing or invalid",
            );
        }
        selected_positions.push(position);
    }
    ObservedNeuronPage {
        observations,
        selected_positions,
        issues,
        continuation_error: (response.total_pages_available != Some(1)).then(|| {
            page_error(
                settings,
                NeuronPageErrorKind::MissingPageMetadata,
                "Connected neuron request did not return single-page metadata".into(),
                None,
            )
        }),
        total_pages_available: response.total_pages_available,
    }
}
