use crate::types::report::{ReportCollection, ReportPage, ReportResponse};
use candid::CandidType;
use serde::Deserialize;

pub type Args = GetRunRecordsArgs;
pub type Response = ReportResponse<ReportPage>;

#[derive(CandidType, Deserialize, Debug)]
pub struct GetRunRecordsArgs {
    pub run_id: u64,
    pub collection: ReportCollection,
    pub start: u64,
    pub count: u64,
}
