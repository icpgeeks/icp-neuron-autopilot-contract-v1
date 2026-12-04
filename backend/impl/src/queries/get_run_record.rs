use super::report_access;
use contract_canister_api::get_run_record::*;
use ic_cdk_macros::query;

#[query]
fn get_run_record(Args { run_id, key }: Args) -> Response {
    report_access::read(Some(run_id), |runs, _| runs.report_record(run_id, key))
}
