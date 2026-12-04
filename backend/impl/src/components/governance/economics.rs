use candid::CandidType;
use serde::Deserialize;

use crate::components::Settings;

use super::call::{FailureKind, GovernanceFailure};

#[cfg(test)]
pub const METHOD: &str = "get_network_economics_parameters";

#[derive(CandidType, Deserialize)]
pub struct NetworkEconomics {
    pub voting_power_economics: Option<VotingPowerEconomics>,
}

#[derive(CandidType, Deserialize)]
pub struct VotingPowerEconomics {
    pub start_reducing_voting_power_after_seconds: Option<u64>,
}

impl NetworkEconomics {
    pub fn start_reducing_after_seconds(self) -> Result<u64, &'static str> {
        let economics = self
            .voting_power_economics
            .ok_or("Governance did not return voting_power_economics")?;
        economics
            .start_reducing_voting_power_after_seconds
            .ok_or("Governance did not return start_reducing_voting_power_after_seconds")
    }
}

pub fn encode_request(settings: &Settings) -> Result<Vec<u8>, GovernanceFailure> {
    // Empty argument list, not a record or a single null argument.
    candid::encode_args(()).map_err(|error| {
        GovernanceFailure::new(settings, FailureKind::InvalidRequest, error.to_string())
    })
}
