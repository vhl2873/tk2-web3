use soroban_sdk::{contracttype, Address, Env, Vec};

use shared::Envelope;

// Ledgers close roughly every 5 seconds (~17280 ledgers/day). Unlike
// merchant_registry (unbounded merchant list) or factory (unbounded deploy
// history), every piece of state one `allocation` instance holds is small
// and bounded (envelope count <= shared::MAX_PAGE_SIZE, everything else a
// single scalar/address), so it all fits comfortably in the ~100KB instance
// storage cap — no persistent entries needed here.
const LEDGERS_PER_DAY: u32 = 17_280;
const INSTANCE_EXTEND_TO: u32 = 30 * LEDGERS_PER_DAY;
const INSTANCE_THRESHOLD: u32 = 7 * LEDGERS_PER_DAY;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Sender,
    Receiver,
    Registry,
    Token,
    FundedAt,
    Refunded,
    FreeCash,
    Envelopes,
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

pub fn set_sender(env: &Env, sender: &Address) {
    env.storage().instance().set(&DataKey::Sender, sender);
}

pub fn get_sender(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Sender).unwrap()
}

pub fn set_receiver(env: &Env, receiver: &Address) {
    env.storage().instance().set(&DataKey::Receiver, receiver);
}

pub fn get_receiver(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Receiver).unwrap()
}

pub fn set_registry(env: &Env, registry: &Address) {
    env.storage().instance().set(&DataKey::Registry, registry);
}

pub fn get_registry(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Registry).unwrap()
}

pub fn set_token(env: &Env, token: &Address) {
    env.storage().instance().set(&DataKey::Token, token);
}

pub fn get_token(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Token).unwrap()
}

pub fn is_funded(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::FundedAt)
}

pub fn get_funded_at(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::FundedAt)
        .unwrap_or(0)
}

pub fn set_funded_at(env: &Env, at: u64) {
    env.storage().instance().set(&DataKey::FundedAt, &at);
    bump_instance(env);
}

pub fn is_refunded(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::Refunded)
        .unwrap_or(false)
}

pub fn set_refunded(env: &Env) {
    env.storage().instance().set(&DataKey::Refunded, &true);
    bump_instance(env);
}

pub fn get_free_cash(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&DataKey::FreeCash)
        .unwrap_or(0)
}

pub fn set_free_cash(env: &Env, amount: i128) {
    env.storage().instance().set(&DataKey::FreeCash, &amount);
    bump_instance(env);
}

pub fn get_envelopes(env: &Env) -> Vec<Envelope> {
    env.storage()
        .instance()
        .get(&DataKey::Envelopes)
        .unwrap_or(Vec::new(env))
}

pub fn set_envelopes(env: &Env, envelopes: &Vec<Envelope>) {
    env.storage().instance().set(&DataKey::Envelopes, envelopes);
    bump_instance(env);
}
