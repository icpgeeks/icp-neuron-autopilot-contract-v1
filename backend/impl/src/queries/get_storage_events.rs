use common_canister_types::SortingOrder;
use contract_canister_api::get_storage_events::*;
use ic_cdk_macros::query;

#[query]
fn get_storage_events(args: Args) -> Response {
    crate::read_state(|state| {
        let env = state.get_env();
        let model = state.get_model();
        if let Err(error) = model.authorized_storage(env.ic.get_caller()) {
            return Response::Err(error);
        }
        let count = args.count.min(env.settings.max_events_per_page);
        let events = match args.order {
            Some(SortingOrder::Ascending) => {
                model.get_events_with_order(args.start, count, SortingOrder::Ascending)
            }
            Some(SortingOrder::Descending) | None => model.get_events(args.start, count),
        };
        Response::Ok(GetStorageEventsResult {
            total_count: model.events_len(),
            events,
        })
    })
}
