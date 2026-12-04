use super::report_access;
use contract_canister_api::get_run_history::*;
use ic_cdk_macros::query;

#[query]
fn get_run_history(
    Args {
        filter,
        start,
        count,
    }: Args,
) -> Response {
    report_access::read(None, |runs, settings| {
        report_access::validate_count(count, settings)?;
        Ok(runs.report_history(filter, start, count))
    })
}
