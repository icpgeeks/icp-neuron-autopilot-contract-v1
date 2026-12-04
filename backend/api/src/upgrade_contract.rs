use candid::CandidType;
use common_contract_api::SignedContractCertificate;
use serde::{Deserialize, Serialize};

/// Lifecycle input, separate from the service's unchanged init argument.
#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct UpgradeContractArgs {
    pub certificate: SignedContractCertificate,
}
