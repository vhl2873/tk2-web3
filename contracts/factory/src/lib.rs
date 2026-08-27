#![no_std]

mod error;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractevent, contractimpl, Address, BytesN, Env, Vec};

use shared::{AllocationInfo, MAX_PAGE_SIZE};

pub use error::Error;

#[contractevent(topics = ["deployed"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeployedEvent {
    #[topic]
    pub sender: Address,
    #[topic]
    pub receiver: Address,
    pub allocation: Address,
}

#[contract]
pub struct FactoryContract;

#[contractimpl]
impl FactoryContract {
    /// Initializes the factory with an admin and the `merchant_registry`
    /// address every deployed `allocation` will be wired to. Callable once.
    pub fn init(env: Env, admin: Address, merchant_registry: Address) -> Result<(), Error> {
        if storage::has_admin(&env) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        storage::set_admin(&env, &admin);
        storage::set_merchant_registry(&env, &merchant_registry);
        Ok(())
    }

    /// Sets the canonical wasm hash used to deploy new `allocation`
    /// instances. Admin only.
    pub fn set_allocation_wasm(env: Env, wasm_hash: BytesN<32>) -> Result<(), Error> {
        let admin = storage::get_admin(&env)?;
        admin.require_auth();
        storage::set_allocation_wasm(&env, &wasm_hash);
        Ok(())
    }

    /// Deploys a new `allocation` instance for one send: `sender` funds it,
    /// `receiver` spends from it, `token` is the SEP-41/SAC asset moved.
    ///
    /// Deployment is deterministic (address = f(factory, salt)), so the
    /// Soroban host itself rejects a reused salt — factory does not need to
    /// track salts itself.
    ///
    /// Unlike the old crowdfunding factory, this does NOT cross-contract
    /// call into `merchant_registry` at deploy time: the wasm hash is held
    /// locally (via `set_allocation_wasm`), and the registry's address is
    /// simply passed through to the new allocation's constructor — it is
    /// `allocation.redeem()`, not factory, that later calls
    /// `merchant_registry.verify_merchant()`.
    pub fn deploy_allocation(
        env: Env,
        sender: Address,
        receiver: Address,
        token: Address,
        salt: BytesN<32>,
    ) -> Result<Address, Error> {
        sender.require_auth();

        let wasm_hash = storage::get_allocation_wasm(&env)?;
        let merchant_registry = storage::get_merchant_registry(&env)?;

        let allocation_addr = env.deployer().with_current_contract(salt).deploy_v2(
            wasm_hash,
            (sender.clone(), receiver.clone(), merchant_registry, token),
        );

        storage::append_allocation(
            &env,
            &AllocationInfo {
                address: allocation_addr.clone(),
                sender: sender.clone(),
                receiver: receiver.clone(),
                created_at: env.ledger().timestamp(),
            },
        );

        DeployedEvent {
            sender,
            receiver,
            allocation: allocation_addr.clone(),
        }
        .publish(&env);

        Ok(allocation_addr)
    }

    pub fn get_admin(env: Env) -> Result<Address, Error> {
        storage::get_admin(&env)
    }

    pub fn get_merchant_registry(env: Env) -> Result<Address, Error> {
        storage::get_merchant_registry(&env)
    }

    pub fn get_allocation_wasm(env: Env) -> Result<BytesN<32>, Error> {
        storage::get_allocation_wasm(&env)
    }

    pub fn get_allocation_count(env: Env) -> u32 {
        storage::get_allocation_count(&env)
    }

    /// Paginated deploy history, in creation order.
    pub fn list_allocations(env: Env, start: u32, limit: u32) -> Vec<AllocationInfo> {
        let count = storage::get_allocation_count(&env);
        let page_size = limit.min(MAX_PAGE_SIZE);
        let end = start.saturating_add(page_size).min(count);

        let mut result = Vec::new(&env);
        if start >= count {
            return result;
        }
        for index in start..end {
            if let Some(info) = storage::get_allocation_by_index(&env, index) {
                result.push_back(info);
            }
        }
        result
    }
}
