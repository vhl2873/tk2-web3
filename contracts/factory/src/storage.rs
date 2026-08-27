use soroban_sdk::{contracttype, Address, Env};

use crate::error::Error;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Registry,
}

pub fn has_registry(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Registry)
}

pub fn set_registry(env: &Env, registry: &Address) {
    env.storage().instance().set(&DataKey::Registry, registry);
}

pub fn get_registry(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Registry)
        .ok_or(Error::NotInitialized)
}
