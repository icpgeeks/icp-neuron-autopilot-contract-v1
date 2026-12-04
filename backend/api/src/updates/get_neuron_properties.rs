use candid::CandidType;
use serde::Deserialize;

use crate::{
    get_storage_information_query::GetStorageInformationError,
    types::neuron::{NeuronInfo, NeuronInformation, NeuronPageError},
};

pub type Args = GetNeuronPropertiesArgs;
pub type Response = Result<Vec<NeuronPropertiesRow>, GetNeuronPropertiesError>;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetNeuronPropertiesArgs {
    pub neuron_ids: Vec<u64>,
    pub selection_version: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct NeuronPropertiesRow {
    pub neuron_id: u64,
    pub properties: NeuronProperties,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum NeuronProperties {
    Available(NeuronInformation),
    NoDirectAccess {
        neuron: Option<NeuronInformation>,
        info: Option<NeuronInfo>,
    },
    ReadFailed(NeuronPageError),
}

#[derive(CandidType, Deserialize, Debug)]
pub enum GetNeuronPropertiesError {
    NotActivated,
    NotOwner,
    StaleSelectionVersion,
    InvalidNeuronIds,
}

impl From<GetStorageInformationError> for GetNeuronPropertiesError {
    fn from(error: GetStorageInformationError) -> Self {
        match error {
            GetStorageInformationError::NotActivated => Self::NotActivated,
            GetStorageInformationError::NotOwner => Self::NotOwner,
        }
    }
}
