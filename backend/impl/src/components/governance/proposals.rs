use candid::CandidType;
use contract_canister_api::types::events::ProposalPageParameters;
use serde::Deserialize;

use crate::components::Settings;

use super::call::{FailureKind, GovernanceFailure};

pub const METHOD: &str = "list_proposals";
pub const ACCEPT_VOTES: i32 = 1;
pub const VOTE_UNSPECIFIED: i32 = 0;
pub const VOTE_YES: i32 = 1;
pub const VOTE_NO: i32 = 2;

#[derive(CandidType, Deserialize)]
pub struct ProposalId {
    pub id: u64,
}

#[derive(CandidType)]
struct ListProposalInfoRequest {
    include_reward_status: Vec<i32>,
    omit_large_fields: Option<bool>,
    before_proposal: Option<ProposalId>,
    limit: u32,
    exclude_topic: Vec<i32>,
    include_all_manage_neuron_proposals: Option<bool>,
    include_status: Vec<i32>,
    return_self_describing_action: Option<bool>,
}

#[derive(CandidType, Deserialize)]
pub struct ListProposalInfoResponse {
    pub proposal_info: Vec<ProposalInfo>,
}

#[derive(CandidType, Deserialize)]
pub struct ProposalInfo {
    pub id: Option<ProposalId>,
    pub status: i32,
    pub reward_status: i32,
    pub deadline_timestamp_seconds: Option<u64>,
    pub proposal: Option<Proposal>,
    // Keep the wire sequence until duplicates have been inspected.
    pub ballots: Vec<(u64, Ballot)>,
}

#[derive(CandidType, Deserialize)]
pub struct Proposal {
    pub title: Option<String>,
    // Typing this field avoids the decoder's higher charge for skipping it.
    pub summary: Option<String>,
}

#[derive(CandidType, Deserialize)]
pub struct Ballot {
    pub vote: i32,
    pub voting_power: u64,
}

pub fn can_reduce_page(kind: FailureKind) -> bool {
    matches!(
        kind,
        FailureKind::ResponseTooLarge | FailureKind::DecodeQuotaExceeded
    )
}

pub fn request_parameters(before_proposal: Option<u64>, page_size: u64) -> ProposalPageParameters {
    ProposalPageParameters {
        include_reward_status: vec![ACCEPT_VOTES],
        omit_large_fields: Some(true),
        before_proposal,
        page_size,
        exclude_topic: vec![],
        include_all_manage_neuron_proposals: Some(false),
        include_status: vec![],
        return_self_describing_action: Some(false),
    }
}

pub fn encode_prepared_request(
    settings: &Settings,
    parameters: ProposalPageParameters,
) -> Result<Vec<u8>, GovernanceFailure> {
    let invalid = || {
        GovernanceFailure::new(
            settings,
            FailureKind::InvalidRequest,
            "Invalid proposal page size".into(),
        )
    };
    if parameters.page_size == 0 || parameters.page_size > settings.proposals_page_size {
        return Err(invalid());
    }
    let limit = u32::try_from(parameters.page_size).map_err(|_| invalid())?;
    candid::encode_one(ListProposalInfoRequest {
        include_reward_status: parameters.include_reward_status,
        omit_large_fields: parameters.omit_large_fields,
        before_proposal: parameters.before_proposal.map(|id| ProposalId { id }),
        limit,
        exclude_topic: parameters.exclude_topic,
        include_all_manage_neuron_proposals: parameters.include_all_manage_neuron_proposals,
        include_status: parameters.include_status,
        return_self_describing_action: parameters.return_self_describing_action,
    })
    .map_err(|error| {
        GovernanceFailure::new(settings, FailureKind::InvalidRequest, error.to_string())
    })
}
