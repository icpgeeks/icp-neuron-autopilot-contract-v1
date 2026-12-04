use candid::CandidType;
use serde::Deserialize;

pub type Args = SetHubUpgradePermissionArgs;
pub type Response = SetHubUpgradePermissionResponse;

#[derive(CandidType, Deserialize, Debug)]
pub struct SetHubUpgradePermissionArgs {
    pub enabled: bool,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum SetHubUpgradePermissionResponse {
    Ok,
    Err(SetHubUpgradePermissionError),
}

#[derive(CandidType, Deserialize, Debug)]
pub enum ManagementFailureKind {
    InsufficientLiquidCycleBalance,
    CallPerformFailed,
    CallRejected { reject_code: u32 },
    CandidDecodeFailed,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct ManagementFailure {
    pub kind: ManagementFailureKind,
    pub reason: String,
}

#[derive(CandidType, Deserialize, Debug)]
pub enum SetHubUpgradePermissionError {
    ContractNotActivated,
    PermissionDenied,
    CertificateExpired,
    InvalidHub,
    ContractLocked,
    ManagementCallRejected(ManagementFailure),
    ManagementEffectUnknown(ManagementFailure),
}

impl From<Result<(), SetHubUpgradePermissionError>> for SetHubUpgradePermissionResponse {
    fn from(result: Result<(), SetHubUpgradePermissionError>) -> Self {
        match result {
            Ok(()) => Self::Ok,
            Err(error) => Self::Err(error),
        }
    }
}
