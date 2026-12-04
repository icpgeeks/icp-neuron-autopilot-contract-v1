use candid::CandidType;
use serde::Deserialize;

use crate::types::storage::StorageInformation;

pub type Args = GetStorageInformationArgs;
pub type Response = GetStorageInformationResponse;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetStorageInformationArgs {}

#[derive(CandidType, Deserialize, Debug)]
pub enum GetStorageInformationResponse {
    Ok(GetStorageInformationResult),
    Err(GetStorageInformationError),
}

#[derive(CandidType, Deserialize, Debug)]
pub struct GetStorageInformationResult {
    pub storage_information: StorageInformation,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum GetStorageInformationError {
    NotActivated,
    NotOwner,
}

impl From<Result<GetStorageInformationResult, GetStorageInformationError>>
    for GetStorageInformationResponse
{
    fn from(result: Result<GetStorageInformationResult, GetStorageInformationError>) -> Self {
        match result {
            Ok(value) => Self::Ok(value),
            Err(error) => Self::Err(error),
        }
    }
}
