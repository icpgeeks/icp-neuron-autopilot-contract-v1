use super::*;
use crate::{
    model::ContractModel,
    state::CanisterState,
    test_environment::{canister, environment_with_caller},
};
use candid::Principal;
use common_contract_api::{
    init_contract::InitContractArgs, ContractCertificate, SignedContractCertificate,
};

fn deployer() -> Principal {
    Principal::from_slice(&[2])
}

struct Installed;

impl Drop for Installed {
    fn drop(&mut self) {
        crate::take_state();
    }
}

fn install(caller: Principal, code: Option<&str>) -> Installed {
    let args = InitContractArgs {
        root_public_key_raw: Vec::new(),
        certificate: SignedContractCertificate {
            contract_certificate: ContractCertificate {
                hub_canister: Principal::from_slice(&[3]),
                deployer: deployer(),
                contract_template_id: 0,
                contract_canister: canister(),
                contract_wasm_hash: String::new(),
                expiration: 1_000,
            },
            signature: Vec::new(),
        },
        contract_activation_code_hash: code
            .map(|value| get_contract_activation_code_hash(value.to_owned())),
    };
    let model = ContractModel::init(args, 1, 100);
    crate::init_state(CanisterState::new(
        environment_with_caller(Some(caller)),
        model,
    ));
    Installed
}

fn check_code(code: &str) -> CheckPermissionStrategy {
    CheckPermissionStrategy::CheckContractActivationCode {
        code: code.to_owned(),
    }
}

#[test]
fn installation_without_code_allows_only_the_deployer_strategy_and_caller() {
    {
        let _installed = install(deployer(), None);
        assert!(check_permission(CheckPermissionStrategy::CheckCallerIsDeployer).is_ok());
        assert!(matches!(
            check_permission(check_code("test-code")),
            Err(ActivateContractError::ValidationFailed { .. })
        ));
    }
    let _installed = install(Principal::from_slice(&[4]), None);
    assert!(matches!(
        check_permission(CheckPermissionStrategy::CheckCallerIsDeployer),
        Err(ActivateContractError::ValidationFailed { .. })
    ));
}

#[test]
fn installation_with_code_requires_the_matching_code_even_for_the_deployer() {
    {
        let _installed = install(deployer(), Some("test-code"));
        assert!(matches!(
            check_permission(CheckPermissionStrategy::CheckCallerIsDeployer),
            Err(ActivateContractError::ValidationFailed { .. })
        ));
    }
    let _installed = install(Principal::from_slice(&[4]), Some("test-code"));
    assert!(matches!(
        check_permission(check_code("wrong-code")),
        Err(ActivateContractError::ValidationFailed { .. })
    ));
    assert!(check_permission(check_code("test-code")).is_ok());
}

#[test]
fn repeat_activation_returns_the_existing_owner_before_another_management_call() {
    let _installed = install(deployer(), Some("test-code"));
    let owner = Principal::from_slice(&[4]);
    crate::mutate_state(|state| state.get_model_mut().activate(owner, 100, &crate::test_environment::settings_with_first_run_delay(100)));
    let result = futures::executor::block_on(activate_contract_int(Args {
        contract_owner: deployer(),
        check_permission_strategy: check_code("test-code"),
    }));
    assert!(
        matches!(result, Err(ActivateContractError::AlreadyActivated {owner: existing}) if existing == owner)
    );
    crate::read_state(|state| assert_eq!(state.get_model().get_owner(), Some(owner)));
}

#[test]
fn an_elapsed_retry_hint_keeps_a_live_activation_locked() {
    let mut model = ContractModel::open();
    let operation = model.lock_activation(0).unwrap();
    assert_eq!(model.lock_activation(50_000), Err(0));
    assert!(model.owns_activation_lock(operation));
    model.unlock_activation(operation);
    assert!(model.lock_activation(50_000).is_ok());
}

#[test]
fn a_stale_activation_guard_cannot_release_a_newer_operation() {
    let _installed = install(deployer(), None);
    let first = crate::mutate_state(|state| state.get_model_mut().lock_activation(100).unwrap());
    crate::mutate_state(|state| state.get_model_mut().unlock_activation(first));
    let current = crate::mutate_state(|state| state.get_model_mut().lock_activation(200).unwrap());
    assert_ne!(first, current);
    drop(ActivationGuard {
        operation_id: first,
    });
    crate::mutate_state(|state| assert_eq!(state.get_model_mut().lock_activation(300), Err(200)));
    drop(ActivationGuard {
        operation_id: current,
    });
    crate::mutate_state(|state| assert!(state.get_model_mut().lock_activation(300).is_ok()));
}
