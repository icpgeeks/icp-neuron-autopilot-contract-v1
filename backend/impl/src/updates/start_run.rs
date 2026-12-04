use contract_canister_api::{
    get_storage_information_query::GetStorageInformationError, start_run::*,
    types::storage::RunOrigin,
};
use ic_cdk_macros::update;

use crate::{
    handlers::{runs::processor, schedule},
    model::runs::RunUpdateError,
};

#[update]
fn start_run(_args: Args) -> Response {
    let started = crate::mutate_state(|state| {
        state
            .get_model()
            .authorized_storage(state.get_env().ic.get_caller())
            .map_err(access_error)?;
        processor::verify_health(state);
        schedule::verify_health(state);
        processor::start_run(state, RunOrigin::Manual)
            .map(|_| ())
            .map_err(|error| match error {
                RunUpdateError::NotActivated => StartRunError::NotActivated,
                RunUpdateError::AlreadyRunning => StartRunError::AlreadyRunning,
                RunUpdateError::StaleCheckpoint => {
                    panic!("A new run cannot have a stale checkpoint")
                }
            })
    });
    started
        .and_then(|()| {
            crate::queries::get_storage_information_query::get_storage_information_int()
                .map_err(access_error)
        })
        .into()
}

fn access_error(error: GetStorageInformationError) -> StartRunError {
    match error {
        GetStorageInformationError::NotActivated => StartRunError::NotActivated,
        GetStorageInformationError::NotOwner => StartRunError::NotOwner,
    }
}
