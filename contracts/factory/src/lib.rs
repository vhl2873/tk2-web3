#![no_std]

mod error;
mod registry_client;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, BytesN, Env};

use registry_client::RegistryClient;

pub use error::Error;

#[contract]
pub struct FactoryContract;

#[contractimpl]
impl FactoryContract {
    /// Khởi tạo factory với địa chỉ registry. Chỉ gọi được một lần.
    pub fn init(env: Env, registry: Address) -> Result<(), Error> {
        if storage::has_registry(&env) {
            return Err(Error::AlreadyInitialized);
        }
        storage::set_registry(&env, &registry);
        Ok(())
    }

    /// Deploy một campaign contract instance mới và đăng ký nó vào registry.
    ///
    /// Đây là cross-contract call quan trọng nhất của dự án, gồm 2 bước:
    ///
    /// 1) Deploy xác định (deterministic deployment): địa chỉ contract mới
    ///    được tính từ (địa chỉ factory, salt) — KHÔNG ngẫu nhiên. Vì vậy
    ///    cùng một salt luôn ra cùng một địa chỉ; nếu salt đã được dùng để
    ///    deploy trước đó, Soroban host tự chặn (trap "đã tồn tại contract
    ///    ở địa chỉ này") mà factory không cần tự quản lý danh sách salt.
    ///
    /// 2) Đăng ký vào registry: registry.register_campaign() nội bộ gọi
    ///    `factory_address.require_auth()`. Vì factory chính là contract
    ///    đang trực tiếp gọi registry — không phải một tài khoản người dùng
    ///    ký giao dịch — Soroban áp dụng cơ chế "self-authorization": một
    ///    contract luôn được coi là đã tự cấp quyền cho chính địa chỉ của nó
    ///    khi nó là bên gọi trực tiếp trong cùng một lời gọi. Do đó bước này
    ///    thành công mà KHÔNG cần thêm chữ ký nào ngoài chữ ký của `creator`
    ///    đã require_auth ở đầu hàm.
    pub fn deploy_campaign(
        env: Env,
        creator: Address,
        token: Address,
        goal: i128,
        deadline: u64,
        salt: BytesN<32>,
    ) -> Result<Address, Error> {
        // Chỉ chính creator được phép tạo campaign đứng tên mình.
        creator.require_auth();

        let registry_addr = storage::get_registry(&env)?;
        let registry_client = RegistryClient::new(&env, &registry_addr);

        // Gọi thật sang registry để lấy wasm hash chuẩn. Dùng try_ để bắt
        // lỗi "chưa set wasm" một cách graceful, ánh xạ sang Error của
        // factory thay vì để nó panic xuyên qua factory.
        let wasm_hash = match registry_client.try_get_campaign_wasm() {
            Ok(Ok(hash)) => hash,
            _ => return Err(Error::CampaignWasmNotSet),
        };

        let campaign_addr = env
            .deployer()
            .with_current_contract(salt)
            .deploy_v2(wasm_hash, (creator.clone(), token, goal, deadline));

        registry_client.register_campaign(&campaign_addr, &creator);

        Ok(campaign_addr)
    }

    pub fn get_registry(env: Env) -> Result<Address, Error> {
        storage::get_registry(&env)
    }
}
