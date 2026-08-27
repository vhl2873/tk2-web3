use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyFunded = 1,
    NotFunded = 2,
    InvalidAmount = 3,
    InvalidExpiry = 4,
    TooManyEnvelopes = 5,
    AmountOverflow = 6,
    BoundExceedsMax = 7,
    EnvelopeNotFound = 8,
    EnvelopeExpired = 9,
    InsufficientEnvelopeBalance = 10,
    MerchantNotVerified = 11,
    InsufficientFreeCash = 12,
    AlreadyRefunded = 13,
    RefundWindowExpired = 14,
}
