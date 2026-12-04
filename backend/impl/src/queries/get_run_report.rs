use super::report_access;
use contract_canister_api::{get_run_report::*, types::report::ReportReadError};
use ic_cdk_macros::query;

#[query]
fn get_run_report(Args { run_id }: Args) -> Response {
    report_access::read(Some(run_id), |runs, _| {
        let card = runs.get(run_id).ok_or(ReportReadError::RunNotFound)?;
        runs.report_summary(&card)
            .ok_or(ReportReadError::ReportNotFinished)
    })
}
