use common_contract_api::get_contract_certificate::*;
use ic_cdk_macros::update;

#[update]
fn get_contract_certificate(_args: Args) -> Response {
    crate::read_state(|state| {
        Response::Ok(GetContractCertificateResult {
            certificate: state.get_model().get_init_args().certificate.clone(),
        })
    })
}
