use candid::CandidType;
use serde::Deserialize;

use crate::{
    get_storage_information_query::GetStorageInformationError, types::storage::FallbackVote,
};

pub type Args = SetFallbackVoteArgs;
pub type Response = SetFallbackVoteResponse;
pub type SetFallbackVoteResult = crate::get_storage_information_query::GetStorageInformationResult;

#[derive(CandidType, Deserialize, Debug)]
pub struct SetFallbackVoteArgs {
    pub fallback_vote: FallbackVote,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum SetFallbackVoteResponse {
    Ok(SetFallbackVoteResult),
    Err(SetFallbackVoteError),
}

#[derive(CandidType, Deserialize, Debug)]
pub enum SetFallbackVoteError {
    NotActivated,
    NotOwner,
    AlreadyRunning,
}

impl From<GetStorageInformationError> for SetFallbackVoteError {
    fn from(error: GetStorageInformationError) -> Self {
        match error {
            GetStorageInformationError::NotActivated => Self::NotActivated,
            GetStorageInformationError::NotOwner => Self::NotOwner,
        }
    }
}

impl From<Result<SetFallbackVoteResult, SetFallbackVoteError>> for SetFallbackVoteResponse {
    fn from(result: Result<SetFallbackVoteResult, SetFallbackVoteError>) -> Self {
        match result {
            Ok(value) => Self::Ok(value),
            Err(error) => Self::Err(error),
        }
    }
}
