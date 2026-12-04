use candid::CandidType;
use serde::Deserialize;

pub type Args = StartRunArgs;
pub type Response = StartRunResponse;
pub type StartRunResult = crate::get_storage_information_query::GetStorageInformationResult;

#[derive(CandidType, Deserialize, Debug)]
pub struct StartRunArgs {}

#[derive(CandidType, Deserialize, Debug)]
pub enum StartRunResponse {
    Ok(StartRunResult),
    Err(StartRunError),
}

#[derive(CandidType, Deserialize, Debug)]
pub enum StartRunError {
    NotActivated,
    NotOwner,
    AlreadyRunning,
}

impl From<Result<StartRunResult, StartRunError>> for StartRunResponse {
    fn from(result: Result<StartRunResult, StartRunError>) -> Self {
        match result {
            Ok(value) => Self::Ok(value),
            Err(error) => Self::Err(error),
        }
    }
}
