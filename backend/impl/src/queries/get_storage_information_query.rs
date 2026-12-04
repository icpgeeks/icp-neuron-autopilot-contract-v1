use contract_canister_api::{
    get_storage_information_query::*,
    types::storage::{CanisterCyclesState, StorageInformation},
};
use ic_cdk_macros::query;

#[query]
fn get_storage_information_query(_args: Args) -> Response {
    get_storage_information_int().into()
}

pub(crate) fn get_storage_information_int(
) -> Result<GetStorageInformationResult, GetStorageInformationError> {
    crate::read_state(|state| {
        let env = state.get_env();
        let model = state.get_model();
        let storage = model.build_activated_snapshot(
            env.ic.get_caller(),
            env.time.get_current_unix_epoch_time_millis(),
        )?;
        let initial_cycles = model.get_storage().initial_cycles;
        Ok(GetStorageInformationResult {
            storage_information: StorageInformation {
                state: storage,
                update_version: model.event_update_version(),
                canister_cycles_state: CanisterCyclesState {
                    initial_cycles,
                    warning_threshold_cycles: initial_cycles / 100
                        * env.settings.warning_cycles_percent,
                    critical_threshold_cycles: initial_cycles / 100
                        * env.settings.critical_cycles_percent,
                    current_cycles: env.ic.get_canister_metrics().cycles,
                },
            },
        })
    })
}
