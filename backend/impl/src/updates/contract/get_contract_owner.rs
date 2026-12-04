use common_contract_api::get_contract_owner::*;
use ic_cdk_macros::update;

#[update]
fn get_contract_owner(_args: Args) -> Response {
    crate::read_state(|state| match state.get_model().get_owner() {
        Some(owner) => Ok(GetContractOwnerResult { owner }),
        None => Err(GetContractOwnerError::ContractNotActivated),
    })
    .into()
}
