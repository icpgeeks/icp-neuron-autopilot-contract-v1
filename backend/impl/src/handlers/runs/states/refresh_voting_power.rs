use contract_canister_api::types::storage::ProcessingError;
use futures::future::AbortHandle;

use crate::handlers::runs::{actions, processor::ProcessingResult};
use crate::{
    components::Environment,
    model::run_data::{ActionPart, RunCheckpoint},
};

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
    abort_handle: &AbortHandle,
) -> Result<ProcessingResult, ProcessingError> {
    actions::process(env, checkpoint, ActionPart::Refresh, abort_handle).await
}
