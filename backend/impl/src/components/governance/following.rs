use std::collections::BTreeMap;

use common_canister_impl::components::nns::api::{Neuron, NeuronInfo};

const DEFAULT_TOPIC: i32 = 0;
const GOVERNANCE_TOPIC: i32 = 4;
const SNS_AND_NEURONS_FUND_TOPIC: i32 = 14;

// Supported voting topics in the pinned NNS Governance revision:
// https://github.com/dfinity/ic/blob/06c0cbcaa300c63c6023ae553330a97e3bda9ebb/rs/nns/governance/proto/ic_nns_governance/pb/v1/governance.proto#L42
const FOLLOWING_TOPICS: [i32; 16] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 18];

pub(super) fn has_uncovered_topics(neuron: &Neuron) -> Option<bool> {
    let mut configured = BTreeMap::new();
    for (topic, followees) in &neuron.followees {
        if (*topic == DEFAULT_TOPIC || FOLLOWING_TOPICS.contains(topic))
            && configured
                .insert(*topic, !followees.followees.is_empty())
                .is_some()
        {
            return None;
        }
    }

    let default_covered = configured.get(&DEFAULT_TOPIC).copied().unwrap_or(false);
    Some(FOLLOWING_TOPICS.into_iter().any(|topic| {
        let inherits_default = !matches!(topic, GOVERNANCE_TOPIC | SNS_AND_NEURONS_FUND_TOPIC);
        !configured
            .get(&topic)
            .copied()
            .unwrap_or(inherits_default && default_covered)
    }))
}

pub(super) fn same_public_info(first: &NeuronInfo, second: &NeuronInfo) -> bool {
    // Compare the full decoded NNS records only when a public record is duplicated.
    match (candid::encode_one(first), candid::encode_one(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}
