use candid::{encode_one, CandidType};
use serde::Deserialize;

use crate::components::Settings;

use super::call::{FailureKind, GovernanceFailure};

pub const METHOD: &str = "manage_neuron";
pub const UNAVAILABLE: i32 = 2;
pub const NOT_AUTHORIZED: i32 = 3;
pub const LEDGER_UPDATE_ONGOING: i32 = 13;
pub const NEURON_ALREADY_VOTED: i32 = 19;

#[derive(CandidType)]
struct ManageNeuronRequest {
    id: Option<Id>,
    neuron_id_or_subaccount: Option<NeuronIdOrSubaccount>,
    command: Option<Command>,
}

#[derive(CandidType)]
enum NeuronIdOrSubaccount {
    NeuronId(Id),
}

#[derive(CandidType)]
pub struct Id {
    pub id: u64,
}

#[derive(CandidType)]
pub struct RegisterVote {
    pub proposal: Option<Id>,
    pub vote: i32,
}

#[derive(CandidType)]
pub enum Command {
    RegisterVote(RegisterVote),
    RefreshVotingPower {},
}

#[derive(CandidType, Deserialize)]
pub struct Response {
    pub command: Option<ResponseCommand>,
}

#[derive(CandidType, Deserialize)]
pub enum ResponseCommand {
    RegisterVote {},
    RefreshVotingPower {},
    Error(GovernanceError),
}

#[derive(CandidType, Deserialize)]
pub struct GovernanceError {
    pub error_type: i32,
    pub error_message: String,
}

pub fn encode_request(
    settings: &Settings,
    neuron_id: u64,
    command: Command,
) -> Result<Vec<u8>, GovernanceFailure> {
    encode_one(ManageNeuronRequest {
        id: None,
        neuron_id_or_subaccount: Some(NeuronIdOrSubaccount::NeuronId(Id { id: neuron_id })),
        command: Some(command),
    })
    .map_err(|error| {
        GovernanceFailure::new(settings, FailureKind::InvalidRequest, error.to_string())
    })
}
