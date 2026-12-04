use super::report_access;
use contract_canister_api::get_run_records::*;
use ic_cdk_macros::query;

#[query]
fn get_run_records(
    Args {
        run_id,
        collection,
        start,
        count,
    }: Args,
) -> Response {
    report_access::read(Some(run_id), |runs, settings| {
        report_access::validate_count(count, settings)?;
        runs.report_page(run_id, collection, start, count)
    })
}
