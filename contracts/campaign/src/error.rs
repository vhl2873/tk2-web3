use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    NotActive = 2,
    NotFailed = 3,
    NothingToRefund = 4,
    NotSuccessful = 5,
    AlreadyClaimed = 6,
}
