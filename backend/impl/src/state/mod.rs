use crate::{components::Environment, model::ContractModel};
use std::rc::Rc;

pub struct CanisterState {
    env: Rc<Environment>,
    model: ContractModel,
}

impl CanisterState {
    pub fn new(env: Environment, model: ContractModel) -> Self {
        Self {
            env: Rc::new(env),
            model,
        }
    }

    pub fn get_env(&self) -> Rc<Environment> {
        Rc::clone(&self.env)
    }

    pub fn get_model(&self) -> &ContractModel {
        &self.model
    }

    pub fn get_model_mut(&mut self) -> &mut ContractModel {
        &mut self.model
    }
}
