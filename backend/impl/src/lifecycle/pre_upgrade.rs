use ic_cdk_macros::pre_upgrade;

#[pre_upgrade]
fn pre_upgrade() {
    crate::mutate_state(|state| {
        let env = state.get_env();
        let time = env.time.get_current_unix_epoch_time_millis();
        state.get_model_mut().terminate_run_before_upgrade(time);
    });
}
