use soroban_sdk::{contracttype, Address, BytesN, Env};

use shared::CampaignInfo;

use crate::error::Error;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Factory,
    CampaignWasmHash,
    CampaignCount,
    Campaign(u32),
}

pub fn has_admin(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Admin)
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
}

pub fn get_admin(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(Error::NotInitialized)
}

pub fn set_factory(env: &Env, factory: &Address) {
    env.storage().instance().set(&DataKey::Factory, factory);
}

pub fn get_factory(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Factory)
        .ok_or(Error::FactoryNotSet)
}

pub fn set_campaign_wasm(env: &Env, wasm_hash: &BytesN<32>) {
    env.storage()
        .instance()
        .set(&DataKey::CampaignWasmHash, wasm_hash);
}

pub fn get_campaign_wasm(env: &Env) -> Result<BytesN<32>, Error> {
    env.storage()
        .instance()
        .get(&DataKey::CampaignWasmHash)
        .ok_or(Error::CampaignWasmNotSet)
}

pub fn get_campaign_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::CampaignCount)
        .unwrap_or(0)
}

fn set_campaign_count(env: &Env, count: u32) {
    env.storage()
        .instance()
        .set(&DataKey::CampaignCount, &count);
}

pub fn append_campaign(env: &Env, info: &CampaignInfo) -> u32 {
    let count = get_campaign_count(env);
    env.storage()
        .persistent()
        .set(&DataKey::Campaign(count), info);
    set_campaign_count(env, count + 1);
    count
}

pub fn get_campaign(env: &Env, index: u32) -> Option<CampaignInfo> {
    env.storage().persistent().get(&DataKey::Campaign(index))
}
