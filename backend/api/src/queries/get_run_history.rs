use crate::types::report::{ReportResponse, RunReportSummary};
use candid::CandidType;
use serde::Deserialize;

pub type Args = GetRunHistoryArgs;
pub type Response = ReportResponse<GetRunHistoryResult>;

#[derive(CandidType, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunHistoryFilter {
    All,
    Completed,
    Partial,
    Failed,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct GetRunHistoryArgs {
    pub filter: RunHistoryFilter,
    pub start: u64,
    pub count: u64,
}

#[derive(CandidType, Deserialize, Debug)]
pub struct GetRunHistoryResult {
    pub total_count: u64,
    pub runs: Vec<RunReportSummary>,
    /// Number of finished runs retained by policy, if eviction is enabled.
    pub retention_limit: Option<u64>,
}
