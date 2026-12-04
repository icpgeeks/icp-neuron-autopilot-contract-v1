use candid::{CandidType, Principal};
use serde::{Deserialize, Serialize};

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronInformation {
    pub id: u64,
    pub fetched_at: u64,
    pub cached_neuron_stake_e8s: u64,
    pub eight_year_gang_bonus_base_e8s: Option<u64>,
    pub maturity_e8s_equivalent: u64,
    pub staked_maturity_e8s_equivalent: Option<u64>,
    pub neuron_fees_e8s: u64,
    pub auto_stake_maturity: Option<bool>,
    pub joined_community_fund_timestamp_seconds: Option<u64>,
    pub neuron_type: Option<i32>,
    pub controller: Option<Principal>,
    pub hot_keys: Vec<Principal>,
    pub account: Vec<u8>,
    pub kyc_verified: bool,
    pub not_for_profit: bool,
    pub created_timestamp_seconds: u64,
    pub aging_since_timestamp_seconds: u64,
    pub known_neuron_name: Option<String>,
    pub voting_power_refreshed_timestamp_seconds: Option<u64>,
    pub potential_voting_power: Option<u64>,
    pub deciding_voting_power: Option<u64>,
    pub visibility: Option<i32>,
    pub info: Option<NeuronInfo>,
    pub has_uncovered_following_topics: Option<bool>,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronInfo {
    pub dissolve_delay_seconds: u64,
    pub state: i32,
    pub age_seconds: u64,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuronPageCursor {
    pub page_number: u64,
    pub page_size: u64,
}

// Internal normalization result also retains usable rows when pagination metadata is invalid.
#[derive(Clone)]
pub struct NormalizedNeuronPage {
    pub next_cursor: Option<NeuronPageCursor>,
    pub total_pages_available: Option<u64>,
    pub neurons: Vec<NeuronInformation>,
    pub public_only_ids: Vec<u64>,
    pub issues: Vec<NormalizedNeuronIssue>,
    pub continuation_error: Option<NeuronPageError>,
}

#[derive(Clone)]
pub struct NormalizedNeuronIssue {
    pub issue: NeuronPageIssue,
    pub kind: NeuronPageIssueKind,
}

#[derive(Clone, Copy)]
pub enum NeuronPageIssueKind {
    Diagnostic,
    InvalidRecords,
    Input(NeuronInputProblem),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum NeuronInputProblem {
    MissingFullRecord,
    InvalidRefreshTimestamp,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronPageIssue {
    pub neuron_id: Option<u64>,
    pub message: String,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub enum NeuronPageErrorKind {
    InvalidPage,
    CallFailed,
    InsufficientCycles,
    DecodeFailed,
    ResponseTooLarge,
    MissingPageMetadata,
    IncompleteResponse,
}

#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct NeuronPageError {
    pub kind: NeuronPageErrorKind,
    pub message: String,
    pub truncated: bool,
    pub reject_code: Option<u32>,
}
