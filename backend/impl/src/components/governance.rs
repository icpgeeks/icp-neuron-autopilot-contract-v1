use std::collections::{BTreeMap, BTreeSet};

use common_canister_impl::components::nns::api::{ListNeuronsResponse, Neuron};
use contract_canister_api::types::events::NeuronPageParameters;
use contract_canister_api::types::neuron::*;

use super::Settings;
use crate::text::truncate_utf8;
use call::{FailureKind, GovernanceFailure};

pub mod actions;
pub mod call;
pub mod connected;
pub mod economics;
mod following;
pub mod properties;
pub mod proposals;

pub async fn load_neuron_page<E: From<NeuronPageError>>(
    settings: &Settings,
    mut cursor: NeuronPageCursor,
    after_reply: impl Fn() -> Result<(), E>,
) -> Result<(NeuronPageCursor, ListNeuronsResponse), E> {
    loop {
        let args = encode_neuron_page(settings, cursor).map_err(to_page_error)?;
        let response = call::execute(settings, "list_neurons", &args).await;
        after_reply()?;
        match response {
            Ok(response) => return Ok((cursor, response)),
            Err(error) if error.kind == FailureKind::ResponseTooLarge && cursor.page_size > 1 => {
                cursor = smaller_neuron_page(cursor).expect("Page can be reduced");
            }
            Err(error) => return Err(to_page_error(error).into()),
        }
    }
}

pub fn smaller_neuron_page(cursor: NeuronPageCursor) -> Option<NeuronPageCursor> {
    if cursor.page_size <= 1 {
        return None;
    }
    let offset = cursor.page_number.checked_mul(cursor.page_size)?;
    let page_size = (cursor.page_size / 2).max(1);
    Some(NeuronPageCursor {
        page_number: offset / page_size,
        page_size,
    })
}

pub fn neuron_page_parameters(cursor: NeuronPageCursor) -> NeuronPageParameters {
    NeuronPageParameters {
        neuron_ids: vec![],
        include_neurons_readable_by_caller: true,
        include_empty_neurons_readable_by_caller: Some(false),
        include_public_neurons_in_full_neurons: Some(false),
        neuron_subaccounts: None,
        page_number: Some(cursor.page_number),
        page_size: Some(cursor.page_size),
    }
}

pub fn encode_neuron_page(
    settings: &Settings,
    cursor: NeuronPageCursor,
) -> Result<Vec<u8>, GovernanceFailure> {
    encode_prepared_neuron_page(settings, neuron_page_parameters(cursor))
}

pub fn encode_prepared_neuron_page(
    settings: &Settings,
    parameters: NeuronPageParameters,
) -> Result<Vec<u8>, GovernanceFailure> {
    let cursor = NeuronPageCursor {
        page_number: parameters.page_number.ok_or_else(|| {
            GovernanceFailure::new(
                settings,
                FailureKind::InvalidRequest,
                "Missing neuron page number".into(),
            )
        })?,
        page_size: parameters.page_size.ok_or_else(|| {
            GovernanceFailure::new(
                settings,
                FailureKind::InvalidRequest,
                "Missing neuron page size".into(),
            )
        })?,
    };
    if cursor.page_size == 0
        || cursor.page_size > settings.neurons_page_size
        || cursor.page_number.checked_mul(cursor.page_size).is_none()
    {
        return Err(GovernanceFailure::new(
            settings,
            FailureKind::InvalidRequest,
            "Invalid neuron page".into(),
        ));
    }
    candid::encode_one(parameters).map_err(|error| {
        GovernanceFailure::new(settings, FailureKind::InvalidRequest, error.to_string())
    })
}

pub fn normalize_neuron_page(
    settings: &Settings,
    mut cursor: NeuronPageCursor,
    response: ListNeuronsResponse,
    fetched_at: u64,
) -> NormalizedNeuronPage {
    let total_pages_available = response.total_pages_available;
    let mut infos = BTreeMap::new();
    let mut issues = vec![];
    let mut ambiguous_count = false;
    let mut conflicting_following_ids = BTreeSet::new();
    let mut record_issue = |kind, neuron_id, message| {
        issues.push(NormalizedNeuronIssue {
            kind,
            issue: NeuronPageIssue { neuron_id, message },
        })
    };
    for (id, info) in response.neuron_infos {
        match infos.entry(id) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(info);
            }
            std::collections::btree_map::Entry::Occupied(entry) => {
                ambiguous_count = true;
                record_issue(
                    NeuronPageIssueKind::Diagnostic,
                    Some(id),
                    "Duplicate neuron info".into(),
                );
                if !following::same_public_info(entry.get(), &info) {
                    conflicting_following_ids.insert(id);
                }
            }
        }
    }
    let mut full_neurons: BTreeMap<u64, Neuron> = BTreeMap::new();
    let mut neurons = vec![];
    for neuron in response.full_neurons {
        let Some(id) = neuron.id.as_ref().map(|id| id.id) else {
            ambiguous_count = true;
            record_issue(
                NeuronPageIssueKind::InvalidRecords,
                None,
                "Full neuron record has no ID".into(),
            );
            continue;
        };
        match full_neurons.entry(id) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(neuron);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                ambiguous_count = true;
                conflicting_following_ids.insert(id);
                record_issue(
                    NeuronPageIssueKind::InvalidRecords,
                    Some(id),
                    "Duplicate full neuron record".into(),
                );
                if entry
                    .get()
                    .voting_power_refreshed_timestamp_seconds
                    .is_none_or(|time| time > fetched_at / 1000)
                    && neuron
                        .voting_power_refreshed_timestamp_seconds
                        .is_some_and(|time| time <= fetched_at / 1000)
                {
                    entry.insert(neuron);
                }
            }
        }
    }
    for (id, neuron) in full_neurons {
        let info = infos.remove(&id).map(neuron_info);
        if info.is_none() {
            ambiguous_count = true;
            record_issue(
                NeuronPageIssueKind::Diagnostic,
                Some(id),
                "Neuron info is missing".into(),
            );
        }
        if neuron
            .voting_power_refreshed_timestamp_seconds
            .is_none_or(|time| time > fetched_at / 1000)
        {
            record_issue(
                NeuronPageIssueKind::Input(NeuronInputProblem::InvalidRefreshTimestamp),
                Some(id),
                format!(
                    "Voting power refresh timestamp is missing or invalid: {:?}",
                    neuron.voting_power_refreshed_timestamp_seconds,
                ),
            );
        }
        let has_uncovered_following_topics = if conflicting_following_ids.contains(&id) {
            None
        } else {
            following::has_uncovered_topics(&neuron)
        };
        neurons.push(neuron_information(
            id,
            fetched_at,
            neuron,
            info,
            has_uncovered_following_topics,
        ));
    }
    let public_only_ids: Vec<u64> = infos.keys().copied().collect();
    for id in &public_only_ids {
        record_issue(
            NeuronPageIssueKind::Input(NeuronInputProblem::MissingFullRecord),
            Some(*id),
            "Full neuron record is missing".into(),
        );
    }
    let count = neurons.len().saturating_add(public_only_ids.len()) as u64;
    let mut continuation_error = None;
    let mut next_cursor = None;
    match total_pages_available {
        None => continuation_error = Some("Governance did not return total_pages_available"),
        Some(total) if count > cursor.page_size || (total == 0 && count != 0) => {
            continuation_error = Some("Neuron records contradict page metadata");
        }
        Some(total) if cursor.page_number.saturating_add(1) < total => {
            if count == 0 || (count < cursor.page_size && ambiguous_count) {
                continuation_error = Some("Cannot determine the effective neuron page size");
            } else {
                // A complete non-final response exposes the server's effective cap.
                cursor.page_size = count;
                next_cursor = Some(NeuronPageCursor {
                    page_number: cursor.page_number + 1,
                    page_size: cursor.page_size,
                });
            }
        }
        Some(total) if cursor.page_number >= total && count > 0 => {
            continuation_error = Some("Neuron records are outside the available page range");
        }
        _ => {}
    }
    NormalizedNeuronPage {
        next_cursor,
        total_pages_available,
        neurons,
        public_only_ids,
        issues,
        continuation_error: continuation_error.map(|message| {
            page_error(
                settings,
                NeuronPageErrorKind::MissingPageMetadata,
                message.into(),
                None,
            )
        }),
    }
}

fn neuron_info(info: common_canister_impl::components::nns::api::NeuronInfo) -> NeuronInfo {
    NeuronInfo {
        dissolve_delay_seconds: info.dissolve_delay_seconds,
        state: info.state,
        age_seconds: info.age_seconds,
    }
}

fn neuron_information(
    id: u64,
    fetched_at: u64,
    neuron: Neuron,
    info: Option<NeuronInfo>,
    has_uncovered_following_topics: Option<bool>,
) -> NeuronInformation {
    NeuronInformation {
        id,
        fetched_at,
        info,
        has_uncovered_following_topics,
        cached_neuron_stake_e8s: neuron.cached_neuron_stake_e8s,
        eight_year_gang_bonus_base_e8s: neuron.eight_year_gang_bonus_base_e8s,
        maturity_e8s_equivalent: neuron.maturity_e8s_equivalent,
        staked_maturity_e8s_equivalent: neuron.staked_maturity_e8s_equivalent,
        neuron_fees_e8s: neuron.neuron_fees_e8s,
        auto_stake_maturity: neuron.auto_stake_maturity,
        joined_community_fund_timestamp_seconds: neuron.joined_community_fund_timestamp_seconds,
        neuron_type: neuron.neuron_type,
        controller: neuron.controller,
        hot_keys: neuron.hot_keys,
        account: neuron.account.into_vec(),
        kyc_verified: neuron.kyc_verified,
        not_for_profit: neuron.not_for_profit,
        created_timestamp_seconds: neuron.created_timestamp_seconds,
        aging_since_timestamp_seconds: neuron.aging_since_timestamp_seconds,
        known_neuron_name: neuron.known_neuron_data.map(|data| data.name),
        voting_power_refreshed_timestamp_seconds: neuron.voting_power_refreshed_timestamp_seconds,
        potential_voting_power: neuron.potential_voting_power,
        deciding_voting_power: neuron.deciding_voting_power,
        visibility: neuron.visibility,
    }
}

fn to_page_error(error: GovernanceFailure) -> NeuronPageError {
    NeuronPageError {
        kind: match error.kind {
            FailureKind::InvalidRequest => NeuronPageErrorKind::InvalidPage,
            FailureKind::InsufficientCycles => NeuronPageErrorKind::InsufficientCycles,
            FailureKind::ResponseTooLarge => NeuronPageErrorKind::ResponseTooLarge,
            FailureKind::DecodeFailed => NeuronPageErrorKind::DecodeFailed,
            _ => NeuronPageErrorKind::CallFailed,
        },
        message: error.message,
        truncated: error.truncated,
        reject_code: error.reject_code,
    }
}

pub fn page_error(
    settings: &Settings,
    kind: NeuronPageErrorKind,
    mut message: String,
    reject_code: Option<u32>,
) -> NeuronPageError {
    let truncated = truncate_utf8(&mut message, settings.error_message_max_bytes);
    NeuronPageError {
        kind,
        message,
        truncated,
        reject_code,
    }
}
