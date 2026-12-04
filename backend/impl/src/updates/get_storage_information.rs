use contract_canister_api::get_storage_information::*;
use ic_cdk_macros::update;

#[update]
fn get_storage_information(_args: Args) -> Response {
    let access = crate::mutate_state(|state| {
        state
            .get_model()
            .authorized_storage(state.get_env().ic.get_caller())?;
        crate::handlers::runs::processor::verify_health(state);
        crate::handlers::schedule::verify_health(state);
        Ok(())
    });
    access
        .and_then(|()| crate::queries::get_storage_information_query::get_storage_information_int())
        .into()
}
