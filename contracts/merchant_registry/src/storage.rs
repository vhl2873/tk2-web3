use soroban_sdk::{contracttype, Address, Env};

use shared::{Category, MerchantInfo};

use crate::error::Error;

// Soroban ledgers close roughly every 5 seconds (~17280 ledgers/day). Instance
// storage backs small, frequently-read global data (`Admin`, `MerchantCount`)
// so it is bumped generously on every admin write; persistent entries back
// per-merchant records and the listing index, bumped whenever the specific
// key they live under is written.
const LEDGERS_PER_DAY: u32 = 17_280;
const INSTANCE_EXTEND_TO: u32 = 30 * LEDGERS_PER_DAY;
const INSTANCE_THRESHOLD: u32 = 7 * LEDGERS_PER_DAY;
const PERSISTENT_EXTEND_TO: u32 = 90 * LEDGERS_PER_DAY;
const PERSISTENT_THRESHOLD: u32 = 30 * LEDGERS_PER_DAY;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    MerchantCount,
    MerchantIndex(u32),
    Merchant(Address),
}

/// Internal on-chain record for one merchant. `shared::MerchantInfo::active`
/// is NOT stored here — it's derived at read time from `revoked` plus the
/// timelock (see `to_merchant_info`), the same derive-don't-store approach
/// `contracts/campaign` uses for its `State` enum, so it can never drift out
/// of sync with the current ledger time.
#[contracttype]
#[derive(Clone)]
pub struct MerchantRecord {
    pub category: Category,
    pub added_at: u64,
    pub revoked: bool,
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

pub fn has_merchant(env: &Env, merchant: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Merchant(merchant.clone()))
}

pub fn get_merchant_record(env: &Env, merchant: &Address) -> Option<MerchantRecord> {
    env.storage()
        .persistent()
        .get(&DataKey::Merchant(merchant.clone()))
}

pub fn set_merchant_record(env: &Env, merchant: &Address, record: &MerchantRecord) {
    let key = DataKey::Merchant(merchant.clone());
    env.storage().persistent().set(&key, record);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
}

pub fn get_merchant_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::MerchantCount)
        .unwrap_or(0)
}

fn set_merchant_count(env: &Env, count: u32) {
    env.storage()
        .instance()
        .set(&DataKey::MerchantCount, &count);
    bump_instance(env);
}

pub fn append_merchant_index(env: &Env, merchant: &Address) {
    let count = get_merchant_count(env);
    let key = DataKey::MerchantIndex(count);
    env.storage().persistent().set(&key, merchant);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
    set_merchant_count(env, count + 1);
}

pub fn get_merchant_address_by_index(env: &Env, index: u32) -> Option<Address> {
    env.storage()
        .persistent()
        .get(&DataKey::MerchantIndex(index))
}

/// Builds the display-facing `MerchantInfo` for one merchant, deriving
/// `active` from `!revoked && now >= added_at + timelock`.
pub fn to_merchant_info(
    address: Address,
    record: &MerchantRecord,
    now: u64,
    timelock: u64,
) -> MerchantInfo {
    MerchantInfo {
        address,
        category: record.category,
        active: !record.revoked && now >= record.added_at.saturating_add(timelock),
        added_at: record.added_at,
    }
}
