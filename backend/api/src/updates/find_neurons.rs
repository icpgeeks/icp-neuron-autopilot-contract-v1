use candid::CandidType;
use serde::Deserialize;

use crate::{
    get_storage_information_query::GetStorageInformationError,
    types::neuron::{NeuronInformation, NeuronPageCursor, NeuronPageError},
};

pub type Args = FindNeuronsArgs;
pub type Response = Result<FoundNeuronPage, FindNeuronsError>;

#[derive(CandidType, Deserialize, Debug)]
pub struct FindNeuronsArgs {
    pub cursor: Option<NeuronPageCursor>,
    pub selection_version: Option<u64>,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct FoundNeuronPage {
    pub neurons: Vec<NeuronInformation>,
    pub next_cursor: Option<NeuronPageCursor>,
    pub selection_version: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum FindNeuronsError {
    NotActivated,
    NotOwner,
    StaleSelectionVersion,
    LoadFailed(NeuronPageError),
}

impl From<GetStorageInformationError> for FindNeuronsError {
    fn from(error: GetStorageInformationError) -> Self {
        match error {
            GetStorageInformationError::NotActivated => Self::NotActivated,
            GetStorageInformationError::NotOwner => Self::NotOwner,
        }
    }
}

impl From<NeuronPageError> for FindNeuronsError {
    fn from(error: NeuronPageError) -> Self {
        Self::LoadFailed(error)
    }
}
