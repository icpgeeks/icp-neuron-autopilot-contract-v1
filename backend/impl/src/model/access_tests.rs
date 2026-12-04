use super::{ContractModel, GetStorageInformationError};
use candid::Principal;

#[test]
fn storage_is_unavailable_until_activation() {
    let model = ContractModel::open();
    for caller in [Principal::from_slice(&[1]), Principal::anonymous()] {
        assert!(matches!(
            model.authorized_storage(caller),
            Err(GetStorageInformationError::NotActivated)
        ));
    }
}

#[test]
fn activation_grants_storage_access_only_to_the_chosen_owner() {
    let owner = Principal::from_slice(&[1]);
    let mut model = ContractModel::open();
    model.activate(owner, 100, &crate::test_environment::settings_with_first_run_delay(100));
    assert_eq!(model.authorized_storage(owner).unwrap().owner, owner);
    for caller in [Principal::from_slice(&[2]), Principal::anonymous()] {
        assert!(matches!(
            model.authorized_storage(caller),
            Err(GetStorageInformationError::NotOwner)
        ));
    }
}

#[test]
fn an_explicitly_selected_anonymous_owner_can_access_storage() {
    let owner = Principal::anonymous();
    let mut model = ContractModel::open();
    model.activate(owner, 100, &crate::test_environment::settings_with_first_run_delay(100));
    assert_eq!(model.authorized_storage(owner).unwrap().owner, owner);
    assert!(matches!(
        model.authorized_storage(Principal::from_slice(&[1])),
        Err(GetStorageInformationError::NotOwner)
    ));
}
