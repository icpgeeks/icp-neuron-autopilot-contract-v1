use crate::types::report::{ReportRecordKey, ReportResponse, RunReportRecord};
use candid::CandidType;
use serde::Deserialize;

pub type Args = GetRunRecordArgs;
pub type Response = ReportResponse<RunReportRecord>;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetRunRecordArgs {
    pub run_id: u64,
    pub key: ReportRecordKey,
}
