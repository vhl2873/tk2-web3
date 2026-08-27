#![no_std]

mod error;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, BytesN, Env, Vec};

use shared::{CampaignInfo, MAX_PAGE_SIZE};

pub use error::Error;

#[contract]
pub struct RegistryContract;

#[contractimpl]
impl RegistryContract {
    /// Khởi tạo registry với admin. Chỉ gọi được một lần.
    pub fn init(env: Env, admin: Address) -> Result<(), Error> {
        if storage::has_admin(&env) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        storage::set_admin(&env, &admin);
        Ok(())
    }

    /// Đặt wasm hash chuẩn dùng để deploy campaign mới. Chỉ admin.
    pub fn set_campaign_wasm(env: Env, wasm_hash: BytesN<32>) -> Result<(), Error> {
        let admin = storage::get_admin(&env)?;
        admin.require_auth();
        storage::set_campaign_wasm(&env, &wasm_hash);
        Ok(())
    }

    /// Đặt địa chỉ factory hợp lệ duy nhất được phép gọi `register_campaign`.
    /// Chỉ admin.
    pub fn set_factory(env: Env, factory: Address) -> Result<(), Error> {
        let admin = storage::get_admin(&env)?;
        admin.require_auth();
        storage::set_factory(&env, &factory);
        Ok(())
    }

    /// Đăng ký một campaign mới. Chỉ factory (đã set qua `set_factory`)
    /// được phép gọi.
    pub fn register_campaign(
        env: Env,
        campaign_addr: Address,
        creator: Address,
    ) -> Result<(), Error> {
        let factory = storage::get_factory(&env)?;
        factory.require_auth();

        let info = CampaignInfo {
            address: campaign_addr,
            creator,
            created_at: env.ledger().timestamp(),
        };
        storage::append_campaign(&env, &info);
        Ok(())
    }

    /// Trả về danh sách campaign theo trang, bắt đầu từ `start`, tối đa
    /// `limit` phần tử (bị giới hạn ở `MAX_PAGE_SIZE`). Không bao giờ trả
    /// về toàn bộ danh sách không giới hạn.
    pub fn list_campaigns(env: Env, start: u32, limit: u32) -> Vec<CampaignInfo> {
        let count = storage::get_campaign_count(&env);
        let page_size = limit.min(MAX_PAGE_SIZE);
        let end = start.saturating_add(page_size).min(count);

        let mut result = Vec::new(&env);
        if start >= count {
            return result;
        }
        for index in start..end {
            if let Some(info) = storage::get_campaign(&env, index) {
                result.push_back(info);
            }
        }
        result
    }

    pub fn get_admin(env: Env) -> Result<Address, Error> {
        storage::get_admin(&env)
    }

    pub fn get_factory(env: Env) -> Result<Address, Error> {
        storage::get_factory(&env)
    }

    pub fn get_campaign_wasm(env: Env) -> Result<BytesN<32>, Error> {
        storage::get_campaign_wasm(&env)
    }

    pub fn get_campaign_count(env: Env) -> u32 {
        storage::get_campaign_count(&env)
    }
}
