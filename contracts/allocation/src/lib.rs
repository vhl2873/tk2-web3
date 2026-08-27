#![no_std]

mod error;
mod merchant_registry_client;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractevent, contractimpl, token, Address, Env, Vec};

use merchant_registry_client::MerchantRegistryClient;
use shared::{Category, Envelope, MAX_PAGE_SIZE};

pub use error::Error;

/// Sender may bind at most this percentage of the total funded amount into
/// envelopes — the rest is always free cash the receiver fully controls.
/// CLAUDE.md invariant #2: a product/ethics constraint, not a technical
/// default to "tune" when it gets in the way.
const MAX_BOUND_PERCENT: i128 = 70;

/// Buyer's-remorse window: sender can refund the untouched balance only up
/// to this long after funding. CLAUDE.md invariant #5.
const REFUND_WINDOW_SECS: u64 = 24 * 60 * 60;

#[contractevent(topics = ["fund"], data_format = "vec")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FundedEvent {
    #[topic]
    pub sender: Address,
    #[topic]
    pub receiver: Address,
    pub total: i128,
    pub envelope_count: u32,
}

/// Topics `(receiver, merchant)`, data `(envelope_id, amount, remaining)` —
/// the structured event shape CLAUDE.md calls out explicitly for redeem.
/// `data_format = "vec"` keeps data a positional tuple in field declaration
/// order (the default would sort fields alphabetically into a map instead).
#[contractevent(topics = ["redeem"], data_format = "vec")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedeemEvent {
    #[topic]
    pub receiver: Address,
    #[topic]
    pub merchant: Address,
    pub envelope_id: u32,
    pub amount: i128,
    pub remaining: i128,
}

#[contractevent(topics = ["withdraw"], data_format = "vec")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawFreeEvent {
    #[topic]
    pub receiver: Address,
    pub amount: i128,
    pub remaining: i128,
}

#[contractevent(topics = ["sweep"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SweptEvent {
    #[topic]
    pub receiver: Address,
    pub amount: i128,
}

#[contractevent(topics = ["refund"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundedEvent {
    #[topic]
    pub sender: Address,
    pub amount: i128,
}

fn require_active(env: &Env) -> Result<(), Error> {
    if !storage::is_funded(env) {
        return Err(Error::NotFunded);
    }
    if storage::is_refunded(env) {
        return Err(Error::AlreadyRefunded);
    }
    Ok(())
}

#[contract]
pub struct AllocationContract;

#[contractimpl]
impl AllocationContract {
    /// Constructor, called by `factory.deploy_allocation()`. Only wires up
    /// identities — no funds move here. `fund()` is a separate step so the
    /// sender explicitly authorizes the actual transfer.
    pub fn __constructor(
        env: Env,
        sender: Address,
        receiver: Address,
        registry: Address,
        token: Address,
    ) {
        storage::set_sender(&env, &sender);
        storage::set_receiver(&env, &receiver);
        storage::set_registry(&env, &registry);
        storage::set_token(&env, &token);
    }

    /// Funds this allocation: `envelopes` are purpose-bound slices (each a
    /// category, an amount, and an expiry timestamp), `free_cash` is
    /// unconditional money the receiver can withdraw any time. Callable
    /// once, by the sender fixed at deploy time.
    ///
    /// Enforces invariant #2: the sum of all envelope amounts can be at
    /// most `MAX_BOUND_PERCENT` of the total (envelopes + free_cash).
    pub fn fund(
        env: Env,
        envelopes: Vec<(Category, i128, u64)>,
        free_cash: i128,
    ) -> Result<(), Error> {
        if storage::is_funded(&env) {
            return Err(Error::AlreadyFunded);
        }
        let sender = storage::get_sender(&env);
        sender.require_auth();

        if envelopes.len() > MAX_PAGE_SIZE {
            return Err(Error::TooManyEnvelopes);
        }
        if free_cash < 0 {
            return Err(Error::InvalidAmount);
        }

        let now = env.ledger().timestamp();
        let mut stored_envelopes = Vec::new(&env);
        let mut envelope_total: i128 = 0;
        for (category, amount, expires_at) in envelopes.iter() {
            if amount <= 0 {
                return Err(Error::InvalidAmount);
            }
            if expires_at <= now {
                return Err(Error::InvalidExpiry);
            }
            envelope_total = envelope_total
                .checked_add(amount)
                .ok_or(Error::AmountOverflow)?;
            stored_envelopes.push_back(Envelope {
                category,
                balance: amount,
                expires_at,
            });
        }

        let total = envelope_total
            .checked_add(free_cash)
            .ok_or(Error::AmountOverflow)?;
        if total <= 0 {
            return Err(Error::InvalidAmount);
        }

        let bound_lhs = envelope_total
            .checked_mul(100)
            .ok_or(Error::AmountOverflow)?;
        let bound_rhs = total
            .checked_mul(MAX_BOUND_PERCENT)
            .ok_or(Error::AmountOverflow)?;
        if bound_lhs > bound_rhs {
            return Err(Error::BoundExceedsMax);
        }

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &sender,
            env.current_contract_address(),
            &total,
        );

        let envelope_count = stored_envelopes.len();
        storage::set_envelopes(&env, &stored_envelopes);
        storage::set_free_cash(&env, free_cash);
        storage::set_funded_at(&env, now);

        let receiver = storage::get_receiver(&env);
        FundedEvent {
            sender,
            receiver,
            total,
            envelope_count,
        }
        .publish(&env);
        Ok(())
    }

    /// Spends `amount` from envelope `envelope_id` at `merchant`. Requires
    /// `merchant` to be verified by `merchant_registry` under exactly the
    /// envelope's category (invariant #4) and the envelope to not be past
    /// its expiry (use `sweep_expired` for that money instead). Returns the
    /// envelope's remaining balance.
    ///
    /// `envelope_id` is the envelope's index in `get_envelopes`'s return
    /// order — stable, 0-based, never reordered.
    pub fn redeem(
        env: Env,
        merchant: Address,
        envelope_id: u32,
        amount: i128,
    ) -> Result<i128, Error> {
        require_active(&env)?;
        let receiver = storage::get_receiver(&env);
        receiver.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let mut envelopes = storage::get_envelopes(&env);
        let mut envelope = envelopes.get(envelope_id).ok_or(Error::EnvelopeNotFound)?;

        if env.ledger().timestamp() >= envelope.expires_at {
            return Err(Error::EnvelopeExpired);
        }
        if envelope.balance < amount {
            return Err(Error::InsufficientEnvelopeBalance);
        }

        let registry_addr = storage::get_registry(&env);
        let registry_client = MerchantRegistryClient::new(&env, &registry_addr);
        if !registry_client.verify_merchant(&merchant, &envelope.category) {
            return Err(Error::MerchantNotVerified);
        }

        envelope.balance -= amount;
        let remaining = envelope.balance;
        envelopes.set(envelope_id, envelope);
        storage::set_envelopes(&env, &envelopes);

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &env.current_contract_address(),
            merchant.clone(),
            &amount,
        );

        RedeemEvent {
            receiver,
            merchant,
            envelope_id,
            amount,
            remaining,
        }
        .publish(&env);
        Ok(remaining)
    }

    /// Withdraws `amount` from the receiver's free-cash pool. Returns the
    /// remaining free-cash balance.
    pub fn withdraw_free(env: Env, amount: i128) -> Result<i128, Error> {
        require_active(&env)?;
        let receiver = storage::get_receiver(&env);
        receiver.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let balance = storage::get_free_cash(&env);
        if balance < amount {
            return Err(Error::InsufficientFreeCash);
        }
        let remaining = balance - amount;
        storage::set_free_cash(&env, remaining);

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &env.current_contract_address(),
            receiver.clone(),
            &amount,
        );

        WithdrawFreeEvent {
            receiver,
            amount,
            remaining,
        }
        .publish(&env);
        Ok(remaining)
    }

    /// Sweeps every envelope whose expiry has passed into the receiver's
    /// free-cash pool. Invariant #1: expired money becomes the receiver's
    /// free cash — it is NEVER returned to the sender. Permissionless
    /// (no `require_auth`): anyone can trigger this bookkeeping, since it
    /// only ever benefits the receiver and reveals no new information.
    /// Returns the amount swept.
    pub fn sweep_expired(env: Env) -> Result<i128, Error> {
        require_active(&env)?;

        let now = env.ledger().timestamp();
        let mut envelopes = storage::get_envelopes(&env);
        let mut swept: i128 = 0;
        for i in 0..envelopes.len() {
            if let Some(mut envelope) = envelopes.get(i) {
                if now >= envelope.expires_at && envelope.balance > 0 {
                    swept = swept
                        .checked_add(envelope.balance)
                        .ok_or(Error::AmountOverflow)?;
                    envelope.balance = 0;
                    envelopes.set(i, envelope);
                }
            }
        }

        if swept > 0 {
            storage::set_envelopes(&env, &envelopes);
            let free_cash = storage::get_free_cash(&env);
            let new_free_cash = free_cash.checked_add(swept).ok_or(Error::AmountOverflow)?;
            storage::set_free_cash(&env, new_free_cash);

            let receiver = storage::get_receiver(&env);
            SweptEvent {
                receiver,
                amount: swept,
            }
            .publish(&env);
        }
        Ok(swept)
    }

    /// Refunds whatever is left (all envelope balances + free cash) to the
    /// sender. CLAUDE.md invariant #5: only within `REFUND_WINDOW_SECS` of
    /// `fund()` — a buyer's-remorse window, not an escape hatch the sender
    /// can use any time. Marks the allocation refunded; every other
    /// mutating call is rejected afterward.
    pub fn refund(env: Env) -> Result<i128, Error> {
        require_active(&env)?;
        let sender = storage::get_sender(&env);
        sender.require_auth();

        let funded_at = storage::get_funded_at(&env);
        if env.ledger().timestamp() > funded_at.saturating_add(REFUND_WINDOW_SECS) {
            return Err(Error::RefundWindowExpired);
        }

        let mut total = storage::get_free_cash(&env);
        let mut envelopes = storage::get_envelopes(&env);
        for i in 0..envelopes.len() {
            if let Some(mut envelope) = envelopes.get(i) {
                total = total
                    .checked_add(envelope.balance)
                    .ok_or(Error::AmountOverflow)?;
                envelope.balance = 0;
                envelopes.set(i, envelope);
            }
        }
        storage::set_envelopes(&env, &envelopes);
        storage::set_free_cash(&env, 0);
        storage::set_refunded(&env);

        if total > 0 {
            let token_addr = storage::get_token(&env);
            token::Client::new(&env, &token_addr).transfer(
                &env.current_contract_address(),
                sender.clone(),
                &total,
            );
        }

        RefundedEvent {
            sender,
            amount: total,
        }
        .publish(&env);
        Ok(total)
    }

    pub fn get_sender(env: Env) -> Address {
        storage::get_sender(&env)
    }

    pub fn get_receiver(env: Env) -> Address {
        storage::get_receiver(&env)
    }

    pub fn get_token(env: Env) -> Address {
        storage::get_token(&env)
    }

    pub fn get_registry(env: Env) -> Address {
        storage::get_registry(&env)
    }

    pub fn is_funded(env: Env) -> bool {
        storage::is_funded(&env)
    }

    pub fn is_refunded(env: Env) -> bool {
        storage::is_refunded(&env)
    }

    pub fn get_free_cash(env: Env) -> i128 {
        storage::get_free_cash(&env)
    }

    pub fn get_funded_at(env: Env) -> u64 {
        storage::get_funded_at(&env)
    }

    /// Envelope `i`'s id, for `redeem`, equals its index in this Vec.
    pub fn get_envelopes(env: Env) -> Vec<Envelope> {
        storage::get_envelopes(&env)
    }
}
