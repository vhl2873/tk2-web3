use soroban_sdk::{contracttype, Address, BytesN, Env};

use shared::AllocationInfo;

use crate::error::Error;

// Soroban ledgers close roughly every 5 seconds (~17280 ledgers/day). Admin,
// merchant_registry address, allocation wasm hash and the running count are
// all small and read on nearly every call, so they live in instance storage
// and get bumped generously on every admin write. The deploy history itself
// can grow unbounded, so each entry lives in persistent storage, bumped only
// when that specific entry is written.
const LEDGERS_PER_DAY: u32 = 17_280;
const INSTANCE_EXTEND_TO: u32 = 30 * LEDGERS_PER_DAY;
const INSTANCE_THRESHOLD: u32 = 7 * LEDGERS_PER_DAY;
const PERSISTENT_EXTEND_TO: u32 = 90 * LEDGERS_PER_DAY;
const PERSISTENT_THRESHOLD: u32 = 30 * LEDGERS_PER_DAY;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    MerchantRegistry,
    AllocationWasmHash,
    AllocationCount,
    AllocationIndex(u32),
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

pub fn has_admin(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Admin)
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
    bump_instance(env);
}

pub fn get_admin(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(Error::NotInitialized)
}

pub fn set_merchant_registry(env: &Env, registry: &Address) {
    env.storage()
        .instance()
        .set(&DataKey::MerchantRegistry, registry);
    bump_instance(env);
}

pub fn get_merchant_registry(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::MerchantRegistry)
        .ok_or(Error::NotInitialized)
}

pub fn set_allocation_wasm(env: &Env, wasm_hash: &BytesN<32>) {
    env.storage()
        .instance()
        .set(&DataKey::AllocationWasmHash, wasm_hash);
    bump_instance(env);
}

pub fn get_allocation_wasm(env: &Env) -> Result<BytesN<32>, Error> {
    env.storage()
        .instance()
        .get(&DataKey::AllocationWasmHash)
        .ok_or(Error::AllocationWasmNotSet)
}

pub fn get_allocation_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::AllocationCount)
        .unwrap_or(0)
}

fn set_allocation_count(env: &Env, count: u32) {
    env.storage()
        .instance()
        .set(&DataKey::AllocationCount, &count);
    bump_instance(env);
}

pub fn append_allocation(env: &Env, info: &AllocationInfo) {
    let count = get_allocation_count(env);
    let key = DataKey::AllocationIndex(count);
    env.storage().persistent().set(&key, info);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
    set_allocation_count(env, count + 1);
}

pub fn get_allocation_by_index(env: &Env, index: u32) -> Option<AllocationInfo> {
    env.storage()
        .persistent()
        .get(&DataKey::AllocationIndex(index))
}
