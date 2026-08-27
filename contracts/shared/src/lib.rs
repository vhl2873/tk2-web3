#![no_std]

use soroban_sdk::{contracttype, Address};

/// Thông tin một campaign đã đăng ký trong `registry`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CampaignInfo {
    pub address: Address,
    pub creator: Address,
    pub created_at: u64,
}

/// Số phần tử tối đa mà một trang `list_campaigns` có thể trả về.
pub const MAX_PAGE_SIZE: u32 = 50;
