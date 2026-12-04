use crate::types::report::{ReportResponse, RunReportSummary};
use candid::CandidType;
use serde::Deserialize;

pub type Args = GetRunReportArgs;
pub type Response = ReportResponse<RunReportSummary>;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetRunReportArgs {
    pub run_id: u64,
}
