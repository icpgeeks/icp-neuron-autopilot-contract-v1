use common_contract_api::{activate_contract::*, get_contract_activation_code_hash};
use ic_cdk::call::Error;
use ic_cdk::management_canister::{
    update_settings, CanisterSettings, LogVisibility, UpdateSettingsArgs,
};
use ic_cdk_macros::update;

use crate::{get_env, mutate_state, read_state};

#[update]
async fn activate_contract(args: Args) -> Response {
    activate_contract_int(args).await.into()
}

async fn activate_contract_int(
    Args {
        contract_owner,
        check_permission_strategy,
    }: Args,
) -> Result<(), ActivateContractError> {
    let env = get_env();
    check_permission(check_permission_strategy)?;

    let retry_at = env
        .time
        .get_delayed_time_by_delay_millis(env.settings.activation_lock_retry_delay_millis);
    let operation_id = mutate_state(|state| state.get_model_mut().lock_activation(retry_at.time))
        .map_err(|time| ActivateContractError::ContractLocked {
        lock: env.time.get_delayed_time_millis(time),
    })?;
    let guard = ActivationGuard { operation_id };

    // Keep the guard across the management call; controllers and other settings stay unchanged.
    update_settings(&UpdateSettingsArgs {
        canister_id: env.ic.get_canister(),
        settings: CanisterSettings {
            log_visibility: Some(LogVisibility::AllowedViewers(vec![contract_owner])),
            ..Default::default()
        },
    })
    .await
    .map_err(|error| {
        if matches!(&error, Error::InsufficientLiquidCycleBalance(_)) {
            mutate_state(|state| {
                state.get_model().record_cycles_shortage(
                    env.time.get_current_unix_epoch_time_millis(),
                    "activate_contract",
                    None,
                )
            });
        }
        ActivateContractError::ContractCallError {
            reason: format!("Failed to configure private logs: {error}"),
        }
    })?;

    mutate_state(|state| {
        let model = state.get_model_mut();
        if !model.owns_activation_lock(guard.operation_id) {
            return Err(ActivateContractError::ContractCallError {
                reason: "Activation operation no longer owns the lock".to_owned(),
            });
        }
        if let Some(owner) = model.get_owner() {
            return Err(ActivateContractError::AlreadyActivated { owner });
        }
        let time = env.time.get_current_unix_epoch_time_millis();
        time.checked_add(env.settings.first_automatic_run_delay_millis)
            .ok_or_else(|| ActivateContractError::ContractCallError {
                reason: "Cannot schedule the first run".to_owned(),
            })?;
        model.activate(contract_owner, time, &env.settings);
        crate::handlers::schedule::restore_timer(state);
        Ok(())
    })
}

fn check_permission(strategy: CheckPermissionStrategy) -> Result<(), ActivateContractError> {
    read_state(|state| {
        let model = state.get_model();
        if let Some(owner) = model.get_owner() {
            return Err(ActivateContractError::AlreadyActivated { owner });
        }
        let init_args = model.get_init_args();
        let activation_code_hash = init_args.contract_activation_code_hash.as_ref();
        let validation_error = |reason: &str| ActivateContractError::ValidationFailed {
            reason: reason.to_owned(),
        };
        match strategy {
            CheckPermissionStrategy::CheckCallerIsDeployer => {
                if activation_code_hash.is_some() {
                    return Err(validation_error(
                        "Contract can be activated only via activation code",
                    ));
                }
                if state.get_env().ic.get_caller()
                    != init_args.certificate.contract_certificate.deployer
                {
                    return Err(validation_error("caller is not deployer"));
                }
            }
            CheckPermissionStrategy::CheckContractActivationCode { code } => {
                let expected = activation_code_hash.ok_or_else(|| {
                    validation_error("Contract can be activated only via check deployer")
                })?;
                if &get_contract_activation_code_hash(code) != expected {
                    return Err(validation_error("wrong activation code"));
                }
            }
        }
        Ok(())
    })
}

struct ActivationGuard {
    operation_id: u64,
}

impl Drop for ActivationGuard {
    fn drop(&mut self) {
        // CDK 0.19 cleanup drops the future after a callback trap as well as normal exits.
        // Only clear this operation's heap lock; do not write stable memory or call the IC here.
        mutate_state(|state| state.get_model_mut().unlock_activation(self.operation_id));
    }
}

#[cfg(test)]
mod tests;
