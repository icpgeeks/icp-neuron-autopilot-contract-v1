use candid::Principal;
use contract_canister_api::set_hub_upgrade_permission::*;
use ic_cdk::call::{CallErrorExt, Error};
use ic_cdk::management_canister::{update_settings, CanisterSettings, UpdateSettingsArgs};
use ic_cdk_macros::update;

use crate::{get_env, model::processing::ProcessingState, mutate_state, read_state};

#[update]
async fn set_hub_upgrade_permission(args: Args) -> Response {
    set_hub_upgrade_permission_int(args).await.into()
}

async fn set_hub_upgrade_permission_int(
    Args { enabled }: Args,
) -> Result<(), SetHubUpgradePermissionError> {
    let env = get_env();
    let controllers = read_state(|state| {
        let model = state.get_model();
        let owner = model
            .get_owner()
            .ok_or(SetHubUpgradePermissionError::ContractNotActivated)?;
        if owner != env.ic.get_caller() {
            return Err(SetHubUpgradePermissionError::PermissionDenied);
        }
        let certificate = &model.get_init_args().certificate.contract_certificate;
        if env.time.get_current_unix_epoch_time_millis() >= certificate.expiration {
            return Err(SetHubUpgradePermissionError::CertificateExpired);
        }
        if model
            .get_processing_timer()
            .is_some_and(|timer| timer.signal.get() == ProcessingState::Running)
        {
            return Err(SetHubUpgradePermissionError::ContractLocked);
        }
        let mut controllers = vec![env.ic.get_canister()];
        if enabled {
            let hub = certificate.hub_canister;
            if hub == Principal::anonymous() || hub == env.ic.get_canister() {
                return Err(SetHubUpgradePermissionError::InvalidHub);
            }
            controllers.push(hub);
        }
        Ok(controllers)
    })?;

    // Admission is read-only and synchronous. No processor ownership crosses this await.
    update_settings(&UpdateSettingsArgs {
        canister_id: env.ic.get_canister(),
        settings: CanisterSettings {
            controllers: Some(controllers),
            ..Default::default()
        },
    })
    .await
    .map_err(|error| {
        if matches!(&error, Error::InsufficientLiquidCycleBalance(_)) {
            mutate_state(|state| {
                state.get_model().record_cycles_shortage(
                    env.time.get_current_unix_epoch_time_millis(),
                    "set_hub_upgrade_permission",
                    None,
                )
            });
        }
        // A decode failure follows a reply and cannot establish absence of the effect.
        let clean = error.is_clean_reject();
        let kind = match &error {
            Error::InsufficientLiquidCycleBalance(_) => {
                ManagementFailureKind::InsufficientLiquidCycleBalance
            }
            Error::CallPerformFailed(_) => ManagementFailureKind::CallPerformFailed,
            Error::CallRejected(rejection) => ManagementFailureKind::CallRejected {
                reject_code: rejection.raw_reject_code(),
            },
            Error::CandidDecodeFailed(_) => ManagementFailureKind::CandidDecodeFailed,
        };
        let failure = ManagementFailure {
            kind,
            reason: error.to_string(),
        };
        if clean {
            SetHubUpgradePermissionError::ManagementCallRejected(failure)
        } else {
            SetHubUpgradePermissionError::ManagementEffectUnknown(failure)
        }
    })
}
