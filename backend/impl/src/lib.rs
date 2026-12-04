mod components;
mod handlers;
mod lifecycle;
mod model;
mod queries;
mod state;
mod text;
mod updates;

common_canister_impl::canister_state!(state::CanisterState);

fn get_env() -> std::rc::Rc<components::Environment> {
    read_state(|state| state.get_env())
}

#[cfg(test)]
mod test_environment;
