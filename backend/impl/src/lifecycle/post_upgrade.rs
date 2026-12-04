use crate::{components::factory, init_state, model::ContractModel, state::CanisterState};
use candid::Principal;
use common_contract_api::SignedContractCertificate;
use contract_canister_api::upgrade_contract::UpgradeContractArgs;
use ic_canister_sig_creation::CanisterSigPublicKey;
use ic_cdk_macros::post_upgrade;
use ic_signature_verification::verify_canister_sig;

#[post_upgrade]
fn post_upgrade(args: UpgradeContractArgs) {
    let mut model = ContractModel::open();
    validate_certificate(&model, &args.certificate).unwrap_or_else(|reason| ic_cdk::trap(&reason));
    // Verification and replacement share the hook transaction; a trap rolls back pre_upgrade too.
    model.replace_certificate(args.certificate);
    let env = factory::create_environment(model.get_init_args().root_public_key_raw.clone());
    init_state(CanisterState::new(env, model));
    crate::mutate_state(crate::handlers::schedule::restore_after_upgrade);
    super::init::init_http_assets();
    crate::read_state(|state| {
        state
            .get_model()
            .record_completed_upgrade(state.get_env().time.get_current_unix_epoch_time_millis())
    });
    crate::mutate_state(
        crate::handlers::runs::processor::restore_cycle_balance_record_after_upgrade,
    );
    crate::mutate_state(crate::handlers::schedule::processor_released);
    crate::read_state(crate::handlers::history_cleanup::restore_pending);
}

fn validate_certificate(
    model: &ContractModel,
    signed: &SignedContractCertificate,
) -> Result<(), String> {
    const SHA256_HEX_LENGTH: usize = 64;
    const NANOS_PER_MILLISECOND: u64 = 1_000_000;
    let saved = model.get_init_args();
    let certificate = &signed.contract_certificate;
    let canister = ic_cdk::api::canister_self();
    if certificate.contract_canister != canister {
        return Err("Upgrade certificate targets another canister".into());
    }
    if certificate.hub_canister != saved.certificate.contract_certificate.hub_canister {
        return Err("Upgrade certificate changes the Hub".into());
    }
    if certificate.hub_canister == Principal::anonymous() || certificate.hub_canister == canister {
        return Err("Upgrade certificate has an invalid Hub".into());
    }
    if certificate.expiration <= ic_cdk::api::time() / NANOS_PER_MILLISECOND {
        return Err("Upgrade certificate has expired".into());
    }
    if certificate.contract_wasm_hash.len() != SHA256_HEX_LENGTH
        || !certificate
            .contract_wasm_hash
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Upgrade certificate must contain a SHA-256 hex hash".into());
    }
    // The signer attests to this hash. The installer checks the actual blob separately.
    verify_certificate_signature(signed, &saved.root_public_key_raw)
        .map_err(|reason| format!("Invalid upgrade certificate signature: {reason}"))
}

fn verify_certificate_signature(
    signed: &SignedContractCertificate,
    root_public_key_raw: &[u8],
) -> Result<(), String> {
    let certificate = &signed.contract_certificate;
    let public_key_der = CanisterSigPublicKey {
        canister_id: certificate.hub_canister,
        seed: certificate.contract_canister.as_slice().to_vec(),
    }
    .to_der();
    // Preserve Common's signed message and domain while the verifier accepts both
    // legacy and sharded delegation ranges.
    let domain = common_certification::CERTIFICATE_SIG_DOMAIN;
    let mut message = Vec::with_capacity(1 + domain.len() + 32);
    message.push(domain.len() as u8);
    message.extend_from_slice(domain);
    message.extend_from_slice(&common_certification::get_contract_signature_msg(
        certificate,
    ));
    verify_canister_sig(
        &message,
        &signed.signature,
        &public_key_der,
        root_public_key_raw,
    )
}
