use contract_canister_api::get_storage_events_snapshot::{
    Args, Response, StorageEventsSnapshotError,
};
use ic_cdk_macros::query;

const MAX_QUERY_REPLY_BYTES: usize = 3 * 1024 * 1024;

#[query(encode_with = "encode_response")]
fn get_storage_events_snapshot(args: Args) -> Response {
    crate::read_state(|state| {
        let env = state.get_env();
        let model = state.get_model();
        if let Err(error) = model.authorized_storage(env.ic.get_caller()) {
            return Response::Err(error.into());
        }
        model.storage_events_snapshot(
            args,
            env.ic.get_canister(),
            env.settings.max_events_per_page,
        )
    })
}

fn encode_response(response: Response) -> Vec<u8> {
    let bytes = candid::encode_one(response).expect("Encode event snapshot response");
    if bytes.len() <= MAX_QUERY_REPLY_BYTES {
        bytes
    } else {
        candid::encode_one(Response::Err(StorageEventsSnapshotError::ResponseTooLarge))
            .expect("Encode event snapshot size error")
    }
}
