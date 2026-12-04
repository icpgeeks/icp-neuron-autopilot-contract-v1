use candid::CandidType;
use serde::Deserialize;

use crate::get_storage_information_query::GetStorageInformationError;

pub type Args = GetNeuronIdsArgs;
pub type Response = Result<NeuronSelectionPage, GetStorageInformationError>;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetNeuronIdsArgs {
    pub list: NeuronSelectionList,
    /// Zero-based offset in the selected list's numeric ID order.
    pub start: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum NeuronSelectionList {
    Connected,
    Blocked,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct NeuronSelectionPage {
    pub neuron_ids: Vec<u64>,
    pub total_count: u64,
    pub selection_version: u64,
}
