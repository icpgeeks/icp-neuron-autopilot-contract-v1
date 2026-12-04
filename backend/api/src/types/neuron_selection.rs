use candid::CandidType;
use serde::{Deserialize, Serialize};

use crate::get_storage_information_query::{
    GetStorageInformationError, GetStorageInformationResult,
};

pub type Args = ChangeNeuronSelectionArgs;
pub type Response = Result<GetStorageInformationResult, ChangeNeuronSelectionError>;
pub type BulkNeuronSelectionResponse =
    Result<GetStorageInformationResult, BulkNeuronSelectionError>;

pub mod connect_all {
    pub type Args = super::ConnectAllArgs;
    pub type Response = super::BulkNeuronSelectionResponse;
}

pub mod remove_all {
    pub type Args = super::RemoveAllArgs;
    pub type Response = super::BulkNeuronSelectionResponse;
}

#[derive(CandidType, Deserialize, Debug)]
pub struct ChangeNeuronSelectionArgs {
    pub neuron_id: u64,
    pub selection_version: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct ConnectAllArgs {
    pub neuron_ids: Vec<u64>,
    pub selection_version: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct RemoveAllArgs {
    pub selection_version: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug)]
pub enum NeuronSelectionAction {
    Connect,
    Block,
    Disconnect,
    Unblock,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum ChangeNeuronSelectionError {
    NotActivated,
    NotOwner,
    AlreadyRunning,
    StaleSelectionVersion,
    InvalidTransition,
}

impl From<GetStorageInformationError> for ChangeNeuronSelectionError {
    fn from(error: GetStorageInformationError) -> Self {
        match error {
            GetStorageInformationError::NotActivated => Self::NotActivated,
            GetStorageInformationError::NotOwner => Self::NotOwner,
        }
    }
}

#[derive(CandidType, Deserialize, Debug)]
pub enum BulkNeuronSelectionError {
    NotActivated,
    NotOwner,
    AlreadyRunning,
    StaleSelectionVersion,
    InvalidTransition,
    TooManyNeurons { count: u64, limit: u64 },
}

impl From<ChangeNeuronSelectionError> for BulkNeuronSelectionError {
    fn from(error: ChangeNeuronSelectionError) -> Self {
        match error {
            ChangeNeuronSelectionError::NotActivated => Self::NotActivated,
            ChangeNeuronSelectionError::NotOwner => Self::NotOwner,
            ChangeNeuronSelectionError::AlreadyRunning => Self::AlreadyRunning,
            ChangeNeuronSelectionError::StaleSelectionVersion => Self::StaleSelectionVersion,
            ChangeNeuronSelectionError::InvalidTransition => Self::InvalidTransition,
        }
    }
}

impl From<GetStorageInformationError> for BulkNeuronSelectionError {
    fn from(error: GetStorageInformationError) -> Self {
        ChangeNeuronSelectionError::from(error).into()
    }
}
