#![no_std]

use soroban_sdk::{contracttype, Address};

/// Merchant category. An envelope can only be redeemed at a merchant whose
/// verified category matches the envelope's own category.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Category {
    School,
    Pharmacy,
    Clinic,
}

/// One purpose-bound slice of an `allocation`'s funds. `balance` decreases
/// as the receiver redeems against it; once `expires_at` has passed, any
/// remaining `balance` is swept into the allocation's free-cash pool for
/// the receiver (never returned to the sender — see CLAUDE.md invariant #1).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Envelope {
    pub category: Category,
    pub balance: i128,
    pub expires_at: u64,
}

/// A merchant entry as tracked by `merchant_registry`. `active` is false
/// both before its timelock has elapsed and after an admin revocation, so
/// the two "not usable yet" states share one field instead of two.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerchantInfo {
    pub address: Address,
    pub category: Category,
    pub active: bool,
    pub added_at: u64,
}

/// One deployed `allocation` instance as tracked by `factory`, for history
/// listing (a sender's past sends, a receiver's incoming allocations).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationInfo {
    pub address: Address,
    pub sender: Address,
    pub receiver: Address,
    pub created_at: u64,
}

/// Max elements a single page of `list_merchants` / `list_allocations` can
/// return.
pub const MAX_PAGE_SIZE: u32 = 50;
