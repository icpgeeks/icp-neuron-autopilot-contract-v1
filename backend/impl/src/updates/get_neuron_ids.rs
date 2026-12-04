use contract_canister_api::get_neuron_ids::{Args, Response};
use ic_cdk_macros::update;

#[update]
fn get_neuron_ids(args: Args) -> Response {
    crate::read_state(|state| {
        state
            .get_model()
            .neuron_selection_page(state.get_env().ic.get_caller(), args)
    })
}
