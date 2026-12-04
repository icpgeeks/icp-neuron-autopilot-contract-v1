use common_canister_api::get_canister_metrics::*;
use ic_cdk_macros::query;

#[query]
fn get_canister_metrics(_args: Args) -> Response {
    Response::Ok(GetCanisterMetricsResult {
        metrics: crate::get_env().ic.get_canister_metrics(),
    })
}
