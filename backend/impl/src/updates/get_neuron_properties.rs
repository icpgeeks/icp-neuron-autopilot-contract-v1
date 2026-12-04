use contract_canister_api::{get_neuron_properties::*, types::neuron::NeuronPageErrorKind};
use ic_cdk_macros::update;

use crate::{components::governance::properties, get_env, mutate_state, read_state};

#[update]
async fn get_neuron_properties(args: Args) -> Response {
    let env = get_env();
    let caller = env.ic.get_caller();
    let authorize =
        || read_state(|state| state.get_model().authorize_neuron_properties(caller, &args));
    authorize()?;
    let mut rows = Vec::with_capacity(args.neuron_ids.len());
    let mut pending = vec![args.neuron_ids.as_slice()];
    while let Some(ids) = pending.pop() {
        if ids.is_empty() {
            continue;
        }
        // The initial check, and the check after every reply, cover each subsequent send
        // because no other message can run between them and the next await.
        let result = properties::load(&env.settings, ids).await;
        authorize()?;
        let now = env.time.get_current_unix_epoch_time_millis();
        match result {
            Ok(response) => rows.extend(properties::classify(
                &env.settings,
                ids,
                response,
                env.ic.get_canister(),
                now,
            )),
            Err(error)
                if matches!(error.kind, NeuronPageErrorKind::ResponseTooLarge) && ids.len() > 1 =>
            {
                let (first, second) = ids.split_at(ids.len() / 2);
                pending.push(second);
                pending.push(first);
            }
            Err(error) => {
                if matches!(error.kind, NeuronPageErrorKind::InsufficientCycles) {
                    mutate_state(|state| {
                        state
                            .get_model()
                            .record_cycles_shortage(now, "list_neurons", None)
                    });
                }
                rows.extend(ids.iter().map(|&neuron_id| NeuronPropertiesRow {
                    neuron_id,
                    properties: NeuronProperties::ReadFailed(error.clone()),
                }));
            }
        }
    }
    Ok(rows)
}
