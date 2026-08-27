use soroban_sdk::{contracttype, Address, Env};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Creator,
    Token,
    Goal,
    Deadline,
    TotalRaised,
    Contribution(Address),
    Claimed,
}

pub fn set_creator(env: &Env, creator: &Address) {
    env.storage().instance().set(&DataKey::Creator, creator);
}

pub fn get_creator(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Creator).unwrap()
}

pub fn set_token(env: &Env, token: &Address) {
    env.storage().instance().set(&DataKey::Token, token);
}

pub fn get_token(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Token).unwrap()
}

pub fn set_goal(env: &Env, goal: i128) {
    env.storage().instance().set(&DataKey::Goal, &goal);
}

pub fn get_goal(env: &Env) -> i128 {
    env.storage().instance().get(&DataKey::Goal).unwrap()
}

pub fn set_deadline(env: &Env, deadline: u64) {
    env.storage().instance().set(&DataKey::Deadline, &deadline);
}

pub fn get_deadline(env: &Env) -> u64 {
    env.storage().instance().get(&DataKey::Deadline).unwrap()
}

pub fn get_total_raised(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&DataKey::TotalRaised)
        .unwrap_or(0)
}

pub fn add_total_raised(env: &Env, delta: i128) {
    let current = get_total_raised(env);
    env.storage()
        .instance()
        .set(&DataKey::TotalRaised, &(current + delta));
}

pub fn get_contribution(env: &Env, who: &Address) -> i128 {
    env.storage()
        .persistent()
        .get(&DataKey::Contribution(who.clone()))
        .unwrap_or(0)
}

pub fn set_contribution(env: &Env, who: &Address, amount: i128) {
    env.storage()
        .persistent()
        .set(&DataKey::Contribution(who.clone()), &amount);
}

pub fn is_claimed(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::Claimed)
        .unwrap_or(false)
}

pub fn set_claimed(env: &Env) {
    env.storage().instance().set(&DataKey::Claimed, &true);
}
