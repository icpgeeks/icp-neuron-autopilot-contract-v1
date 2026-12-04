use crate::{components::factory, init_state, model::ContractModel, state::CanisterState};
use common_contract_api::init_contract::InitContractArgs;
use ic_cdk_macros::init;
use include_dir::{include_dir, Dir};

#[init]
fn init(args: InitContractArgs) {
    let env = factory::create_environment(args.root_public_key_raw.clone());
    let time = env.time.get_current_unix_epoch_time_millis();
    let cycles = env.ic.get_canister_metrics().cycles;
    let model = ContractModel::init(args, time, cycles);
    init_state(CanisterState::new(env, model));
    init_http_assets();
    crate::read_state(|state| {
        let env = state.get_env();
        state
            .get_model()
            .record_installation_memory(env.time.get_current_unix_epoch_time_millis());
    });
    ic_cdk::println!("ICP Neuron Autopilot installed");
}

static ASSETS_DIR: Dir<'_> = include_dir!("$CONTRACT_ASSETS_DIR");

pub(super) fn init_http_assets() {
    common_embed_assets::certify_precompressed_assets(
        &ASSETS_DIR,
        Some(ic_cdk::api::canister_self().to_text().as_str()),
    );
}
