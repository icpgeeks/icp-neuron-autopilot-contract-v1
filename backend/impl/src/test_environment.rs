use crate::components::{factory, Environment};
use candid::Principal;
use common_canister_impl::components::ic::Ic;
use common_canister_types::CanisterMetrics;
use std::rc::Rc;

pub(crate) fn canister() -> Principal {
    Principal::from_slice(&[1])
}

pub(crate) fn environment() -> Environment {
    environment_with_caller(None)
}

pub(crate) fn settings_with_first_run_delay(delay: u64) -> crate::components::Settings {
    let mut settings = environment().settings;
    settings.first_automatic_run_delay_millis = delay;
    settings
}

pub(crate) fn start_due_run(
    model: &mut crate::model::ContractModel,
    now: u64,
    settings: &crate::components::Settings,
) -> crate::model::run_data::RunCheckpoint {
    use crate::model::adaptive_schedule::delivery::{Decision, Trigger};
    use contract_canister_api::types::storage::RunOrigin;

    let Decision::Start(due) = model.adaptive_decision(Trigger::Health, now) else {
        panic!("Expected a due automatic run");
    };
    model.begin_run_with_roles(now, RunOrigin::Timer, settings, Some(due)).unwrap()
}

pub(crate) fn environment_with_caller(caller: Option<Principal>) -> Environment {
    let mut env = factory::create_environment(Vec::new());
    env.ic = Rc::new(TestIc { caller });
    env
}

struct TestIc {
    caller: Option<Principal>,
}

impl Ic for TestIc {
    fn get_canister(&self) -> Principal {
        canister()
    }
    fn get_root_public_key_raw(&self) -> &[u8] {
        panic!("unexpected root key read")
    }
    fn get_canister_metrics(&self) -> CanisterMetrics {
        panic!("unexpected metrics read")
    }
    fn get_caller(&self) -> Principal {
        self.caller.expect("unexpected caller read")
    }
    fn is_caller_anonymous(&self) -> bool {
        self.get_caller() == Principal::anonymous()
    }
    fn set_certified_data(&self, _: &[u8]) {
        panic!("unexpected certified data write")
    }
    fn get_cost_create_canister(&self) -> u128 {
        panic!("unexpected management call")
    }
}
