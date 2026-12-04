use contract_canister_api::set_fallback_vote::*;
use ic_cdk_macros::update;

#[update]
fn set_fallback_vote(Args { fallback_vote }: Args) -> Response {
    let updated = crate::mutate_state(|state| {
        let env = state.get_env();
        state.get_model_mut().set_fallback_vote(
            env.ic.get_caller(),
            env.time.get_current_unix_epoch_time_millis(),
            fallback_vote,
        )
    });
    updated
        .and_then(|()| {
            crate::queries::get_storage_information_query::get_storage_information_int()
                .map_err(SetFallbackVoteError::from)
        })
        .into()
}
