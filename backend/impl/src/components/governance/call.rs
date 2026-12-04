use candid::{de::DecoderConfig, CandidType};
use ic_cdk::call::{Call, CallErrorExt, CallFailed, RejectCode};
use serde::de::DeserializeOwned;

use crate::components::Settings;
use crate::text::truncate_utf8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    InvalidRequest,
    SendFailed,
    InsufficientCycles,
    Rejected,
    Unknown,
    ResponseTooLarge,
    DecodeFailed,
    DecodeQuotaExceeded,
}

pub struct GovernanceFailure {
    pub kind: FailureKind,
    pub message: String,
    pub truncated: bool,
    pub reject_code: Option<u32>,
    pub retryable: bool,
    pub effect_unknown: bool,
    pub sent: bool,
}

impl GovernanceFailure {
    pub fn new(settings: &Settings, kind: FailureKind, mut message: String) -> Self {
        let truncated = truncate_utf8(&mut message, settings.error_message_max_bytes);
        let effect_unknown = matches!(
            kind,
            FailureKind::Unknown
                | FailureKind::DecodeFailed
                | FailureKind::DecodeQuotaExceeded
                | FailureKind::ResponseTooLarge
        );
        let sent = !matches!(
            kind,
            FailureKind::InvalidRequest | FailureKind::SendFailed | FailureKind::InsufficientCycles
        );
        Self {
            kind,
            message,
            truncated,
            reject_code: None,
            retryable: false,
            effect_unknown,
            sent,
        }
    }
}

#[cfg(test)]
type TestTransport = Box<dyn FnMut(&Settings, &str, &[u8]) -> Vec<u8>>;

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_TRANSPORT: std::cell::RefCell<Option<TestTransport>> =
        const { std::cell::RefCell::new(None) };
}

// Exactly one transport attempt. Retry and pagination belong to the caller.
pub async fn execute<T: CandidType + DeserializeOwned>(
    settings: &Settings,
    method: &str,
    args: &[u8],
) -> Result<T, GovernanceFailure> {
    #[cfg(test)]
    if let Some(bytes) = TEST_TRANSPORT.with_borrow_mut(|transport| {
        transport
            .as_mut()
            .map(|transport| transport(settings, method, args))
    }) {
        return decode_reply(settings, method, &bytes).0;
    }
    execute_with_reply_size::<T>(settings, method, args).await.0
}

pub async fn execute_with_reply_size<T: CandidType + DeserializeOwned>(
    settings: &Settings,
    method: &str,
    args: &[u8],
) -> (Result<T, GovernanceFailure>, usize) {
    let bytes = match receive(settings, method, args).await {
        Ok(bytes) => bytes,
        Err(error) => return (Err(error), 0),
    };
    decode_reply(settings, method, &bytes)
}

fn decode_reply<T: CandidType + DeserializeOwned>(
    settings: &Settings,
    method: &str,
    bytes: &[u8],
) -> (Result<T, GovernanceFailure>, usize) {
    let size = bytes.len();
    if size > settings.governance_response_max_bytes {
        return (
            Err(GovernanceFailure::new(
                settings,
                FailureKind::ResponseTooLarge,
                "Governance response exceeds the configured byte limit".into(),
            )),
            size,
        );
    }
    let mut config = DecoderConfig::new();
    config
        .set_decoding_quota(settings.governance_decoding_quota)
        .set_skipping_quota(settings.governance_skipping_quota);
    let decoded = candid::utils::decode_one_with_config(bytes, &config)
        .map_err(|error| classify_decode_failure(settings, method, error));
    (decoded, size)
}

fn classify_decode_failure(
    settings: &Settings,
    method: &str,
    error: candid::Error,
) -> GovernanceFailure {
    if let (super::proposals::METHOD, candid::Error::Custom(source)) = (method, &error) {
        // Candid 0.10.24 wraps both limits in the same outer error.
        let reason = source.root_cause().to_string();
        if matches!(
            reason.as_str(),
            "Decoding cost exceeds the limit" | "Skipping cost exceeds the limit"
        ) {
            return GovernanceFailure::new(settings, FailureKind::DecodeQuotaExceeded, reason);
        }
    }
    GovernanceFailure::new(settings, FailureKind::DecodeFailed, error.to_string())
}

async fn receive(
    settings: &Settings,
    method: &str,
    args: &[u8],
) -> Result<Vec<u8>, GovernanceFailure> {
    let response = Call::bounded_wait(settings.governance_canister_id, method)
        .change_timeout(settings.governance_timeout_seconds)
        .with_raw_args(args)
        .await
        .map_err(|error| classify_failure(settings, error))?;
    let bytes = response.into_bytes();
    Ok(bytes)
}

fn classify_failure(settings: &Settings, error: CallFailed) -> GovernanceFailure {
    let mut failure = GovernanceFailure::new(settings, FailureKind::Rejected, error.to_string());
    failure.effect_unknown = !error.is_clean_reject();
    match error {
        CallFailed::InsufficientLiquidCycleBalance(_) => {
            failure.sent = false;
            failure.kind = FailureKind::InsufficientCycles;
            failure.retryable = true;
        }
        CallFailed::CallPerformFailed(_) => {
            failure.sent = false;
            failure.kind = FailureKind::SendFailed;
            failure.retryable = true;
        }
        CallFailed::CallRejected(rejection) => {
            failure.reject_code = Some(rejection.raw_reject_code());
            let message = rejection.reject_message();
            if message.contains("ic0.msg_reply_data_append: application payload size (")
                && message.contains("cannot be larger than")
            {
                failure.kind = FailureKind::ResponseTooLarge;
            } else {
                match rejection.reject_code() {
                    Ok(RejectCode::SysTransient) => failure.retryable = true,
                    Ok(RejectCode::SysUnknown) => {
                        failure.kind = FailureKind::Unknown;
                        failure.retryable = true;
                    }
                    _ => {}
                }
            }
        }
    }
    failure
}
