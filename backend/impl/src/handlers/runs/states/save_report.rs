use contract_canister_api::types::storage::ProcessingError;

use crate::handlers::runs::{processor::ProcessingResult, requests::model_error};
use crate::{components::Environment, model::run_data::*, mutate_state};

pub async fn process(
    env: &Environment,
    checkpoint: RunCheckpoint,
) -> Result<ProcessingResult, ProcessingError> {
    let now = env.time.get_current_unix_epoch_time_millis();
    mutate_state(|state| {
        let model = state.get_model_mut();
        let Some(card) = model
            .get_active_run()
            .filter(|card| card.checkpoint() == Some(checkpoint))
        else {
            return Ok(ProcessingResult::Stale);
        };
        if !card
            .work
            .as_ref()
            .is_some_and(|work| matches!(work.position, RunPosition::SaveReport))
        {
            return Ok(ProcessingResult::Stale);
        }
        for part in [&card.voting, &card.refresh] {
            if !part.preparation_complete
                || part.in_flight != 0
                || part.pending_uncertain != 0
                || part.processed != part.required
            {
                return Err(model_error(env, "Cannot finalize unfinished actions"));
            }
        }
        model
            .finish_run(now, checkpoint, None)
            .map_err(|error| model_error(env, error))?;
        Ok(ProcessingResult::Continue)
    })
}
