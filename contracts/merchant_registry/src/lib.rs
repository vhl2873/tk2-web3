#![no_std]

mod error;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractevent, contractimpl, Address, Env, Vec};

use shared::{Category, MerchantInfo, MAX_PAGE_SIZE};
use storage::MerchantRecord;

pub use error::Error;

/// Delay between `add_merchant` and a merchant becoming usable by
/// `verify_merchant`. Gives the admin (or anyone watching events on-chain) a
/// window to catch a mistaken or malicious registration before it can accept
/// any redemption. Value is a placeholder pending product sign-off — flagged
/// to the user, not silently assumed final.
pub const MERCHANT_TIMELOCK_SECS: u64 = 24 * 60 * 60;

#[contractevent(topics = ["merchant_added"], data_format = "vec")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerchantAddedEvent {
    #[topic]
    pub merchant: Address,
    pub category: Category,
    pub active_at: u64,
}

#[contractevent(topics = ["merchant_revoked"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerchantRevokedEvent {
    #[topic]
    pub merchant: Address,
}

#[contract]
pub struct MerchantRegistryContract;

#[contractimpl]
impl MerchantRegistryContract {
    /// Initializes the registry with an admin. Callable once.
    pub fn init(env: Env, admin: Address) -> Result<(), Error> {
        if storage::has_admin(&env) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        storage::set_admin(&env, &admin);
        Ok(())
    }

    /// Registers a new merchant under `category`. Admin only. The merchant
    /// stays unusable by `verify_merchant` until `MERCHANT_TIMELOCK_SECS`
    /// has elapsed since this call (see the constant's doc comment).
    pub fn add_merchant(env: Env, merchant: Address, category: Category) -> Result<(), Error> {
        let admin = storage::get_admin(&env)?;
        admin.require_auth();

        if storage::has_merchant(&env, &merchant) {
            return Err(Error::MerchantAlreadyRegistered);
        }

        let added_at = env.ledger().timestamp();
        storage::set_merchant_record(
            &env,
            &merchant,
            &MerchantRecord {
                category,
                added_at,
                revoked: false,
            },
        );
        storage::append_merchant_index(&env, &merchant);

        MerchantAddedEvent {
            merchant,
            category,
            active_at: added_at.saturating_add(MERCHANT_TIMELOCK_SECS),
        }
        .publish(&env);
        Ok(())
    }

    /// Permanently revokes a merchant. Admin only. Revocation is final by
    /// design — a revoked address's record is kept (for history/audit) but
    /// can never be re-added or reactivated, so there is no path to quietly
    /// restoring a merchant the admin decided was bad.
    pub fn revoke_merchant(env: Env, merchant: Address) -> Result<(), Error> {
        let admin = storage::get_admin(&env)?;
        admin.require_auth();

        let mut record =
            storage::get_merchant_record(&env, &merchant).ok_or(Error::MerchantNotFound)?;
        record.revoked = true;
        storage::set_merchant_record(&env, &merchant, &record);

        MerchantRevokedEvent { merchant }.publish(&env);
        Ok(())
    }

    /// Cross-contract entry point used by `allocation.redeem()`: true iff
    /// `merchant` is registered, not revoked, past its timelock, and
    /// registered under exactly `category`. Read-only — no `require_auth`,
    /// callable by any contract or account.
    pub fn verify_merchant(env: Env, merchant: Address, category: Category) -> bool {
        let Some(record) = storage::get_merchant_record(&env, &merchant) else {
            return false;
        };
        if record.revoked || record.category != category {
            return false;
        }
        env.ledger().timestamp() >= record.added_at.saturating_add(MERCHANT_TIMELOCK_SECS)
    }

    pub fn get_merchant(env: Env, merchant: Address) -> Result<MerchantInfo, Error> {
        let record =
            storage::get_merchant_record(&env, &merchant).ok_or(Error::MerchantNotFound)?;
        Ok(storage::to_merchant_info(
            merchant,
            &record,
            env.ledger().timestamp(),
            MERCHANT_TIMELOCK_SECS,
        ))
    }

    /// Paginated merchant listing, `active` derived at call time. Never
    /// returns more than `MAX_PAGE_SIZE` entries regardless of `limit`.
    pub fn list_merchants(env: Env, start: u32, limit: u32) -> Vec<MerchantInfo> {
        let count = storage::get_merchant_count(&env);
        let page_size = limit.min(MAX_PAGE_SIZE);
        let end = start.saturating_add(page_size).min(count);

        let mut result = Vec::new(&env);
        if start >= count {
            return result;
        }
        let now = env.ledger().timestamp();
        for index in start..end {
            if let Some(address) = storage::get_merchant_address_by_index(&env, index) {
                if let Some(record) = storage::get_merchant_record(&env, &address) {
                    result.push_back(storage::to_merchant_info(
                        address,
                        &record,
                        now,
                        MERCHANT_TIMELOCK_SECS,
                    ));
                }
            }
        }
        result
    }

    pub fn get_admin(env: Env) -> Result<Address, Error> {
        storage::get_admin(&env)
    }

    pub fn get_merchant_count(env: Env) -> u32 {
        storage::get_merchant_count(&env)
    }
}
