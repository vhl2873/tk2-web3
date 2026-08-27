#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    token, Address, Env, IntoVal, Vec,
};

use merchant_registry::{
    MerchantRegistryContract, MerchantRegistryContractClient, MERCHANT_TIMELOCK_SECS,
};
use shared::Category;

use crate::{AllocationContract, AllocationContractClient, Error};

struct Setup<'a> {
    env: Env,
    allocation: AllocationContractClient<'a>,
    allocation_id: Address,
    sender: Address,
    receiver: Address,
    registry: MerchantRegistryContractClient<'a>,
    token_client: token::Client<'a>,
    asset_client: token::StellarAssetClient<'a>,
    token_address: Address,
    registry_id: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_address = sac.address();
    let token_client = token::Client::new(&env, &token_address);
    let asset_client = token::StellarAssetClient::new(&env, &token_address);

    let registry_id = env.register(MerchantRegistryContract, ());
    let registry = MerchantRegistryContractClient::new(&env, &registry_id);
    let admin = Address::generate(&env);
    registry.init(&admin);

    let sender = Address::generate(&env);
    let receiver = Address::generate(&env);
    let allocation_id = env.register(
        AllocationContract,
        (
            sender.clone(),
            receiver.clone(),
            registry_id.clone(),
            token_address.clone(),
        ),
    );
    let allocation = AllocationContractClient::new(&env, &allocation_id);

    Setup {
        env,
        allocation,
        allocation_id,
        sender,
        receiver,
        registry,
        token_client,
        asset_client,
        token_address,
        registry_id,
    }
}

/// Registers `merchant` under `category` and fast-forwards past its
/// timelock, so it reads as verifiable right away.
fn add_active_merchant(s: &Setup, category: Category) -> Address {
    let merchant = Address::generate(&s.env);
    s.registry.add_merchant(&merchant, &category);
    let now = s.env.ledger().timestamp();
    s.env.ledger().set_timestamp(now + MERCHANT_TIMELOCK_SECS);
    merchant
}

fn no_envelopes(env: &Env) -> Vec<(Category, i128, u64)> {
    Vec::new(env)
}

#[test]
fn test_constructor_stores_identities() {
    let s = setup();
    assert_eq!(s.allocation.get_sender(), s.sender);
    assert_eq!(s.allocation.get_receiver(), s.receiver);
    assert_eq!(s.allocation.get_registry(), s.registry_id);
    assert_eq!(s.allocation.get_token(), s.token_address);
    assert!(!s.allocation.is_funded());
}

#[test]
fn test_fund_success_transfers_total_and_stores_envelopes() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);

    let expires_at = 10_000_000u64;
    let envelopes = Vec::from_array(&s.env, [(Category::School, 400i128, expires_at)]);
    s.allocation.fund(&envelopes, &600i128);

    assert!(s.allocation.is_funded());
    assert_eq!(s.token_client.balance(&s.allocation_id), 1_000);
    assert_eq!(s.token_client.balance(&s.sender), 0);
    assert_eq!(s.allocation.get_free_cash(), 600);

    let stored = s.allocation.get_envelopes();
    assert_eq!(stored.len(), 1);
    let envelope = stored.get(0).unwrap();
    assert_eq!(envelope.category, Category::School);
    assert_eq!(envelope.balance, 400);
    assert_eq!(envelope.expires_at, expires_at);
}

#[test]
fn test_fund_wrong_caller_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let attacker = Address::generate(&s.env);
    let envelopes = no_envelopes(&s.env);

    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.allocation_id,
            fn_name: "fund",
            args: (envelopes.clone(), 1_000i128).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);

    let result = s.allocation.try_fund(&envelopes, &1_000i128);
    assert!(result.is_err());
}

#[test]
fn test_fund_already_funded_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &2_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);

    let result = s.allocation.try_fund(&envelopes, &1_000i128);
    assert_eq!(result, Err(Ok(Error::AlreadyFunded)));
}

#[test]
fn test_fund_invalid_envelope_amount_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::School, 0i128, 10_000_000u64)]);
    let result = s.allocation.try_fund(&envelopes, &1_000i128);
    assert_eq!(result, Err(Ok(Error::InvalidAmount)));
}

#[test]
fn test_fund_invalid_expiry_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    // Ledger starts at timestamp 0, so expires_at=0 is not in the future.
    let envelopes = Vec::from_array(&s.env, [(Category::School, 100i128, 0u64)]);
    let result = s.allocation.try_fund(&envelopes, &900i128);
    assert_eq!(result, Err(Ok(Error::InvalidExpiry)));
}

#[test]
fn test_fund_bound_exceeds_max_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    // 701 / 1000 = 70.1% > MAX_BOUND_PERCENT (70%).
    let envelopes = Vec::from_array(&s.env, [(Category::School, 701i128, 10_000_000u64)]);
    let result = s.allocation.try_fund(&envelopes, &299i128);
    assert_eq!(result, Err(Ok(Error::BoundExceedsMax)));
}

#[test]
fn test_fund_exactly_at_max_bound_succeeds() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    // 700 / 1000 = exactly 70%, the boundary itself must be allowed.
    let envelopes = Vec::from_array(&s.env, [(Category::School, 700i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &300i128);
    assert!(s.allocation.is_funded());
}

#[test]
fn test_fund_too_many_envelopes_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let mut envelopes = Vec::new(&s.env);
    for _ in 0..51 {
        envelopes.push_back((Category::School, 1i128, 10_000_000u64));
    }
    let result = s.allocation.try_fund(&envelopes, &0i128);
    assert_eq!(result, Err(Ok(Error::TooManyEnvelopes)));
}

#[test]
fn test_redeem_success_matching_category() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);

    let merchant = add_active_merchant(&s, Category::Pharmacy);

    let remaining = s.allocation.redeem(&merchant, &0u32, &150i128);
    assert_eq!(remaining, 250);
    assert_eq!(s.token_client.balance(&merchant), 150);
    assert_eq!(s.token_client.balance(&s.allocation_id), 1_000 - 150);

    let stored = s.allocation.get_envelopes();
    assert_eq!(stored.get(0).unwrap().balance, 250);
}

#[test]
fn test_redeem_wrong_category_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);

    let merchant = add_active_merchant(&s, Category::School);

    let result = s.allocation.try_redeem(&merchant, &0u32, &100i128);
    assert_eq!(result, Err(Ok(Error::MerchantNotVerified)));
}

#[test]
fn test_redeem_unregistered_merchant_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);

    let stranger = Address::generate(&s.env);
    let result = s.allocation.try_redeem(&stranger, &0u32, &100i128);
    assert_eq!(result, Err(Ok(Error::MerchantNotVerified)));
}

#[test]
fn test_redeem_expired_envelope_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 100u64)]);
    s.allocation.fund(&envelopes, &600i128);

    // Advancing the merchant past its timelock also pushes ledger time past
    // the envelope's expiry (100s) — exactly the ordering redeem must catch.
    let merchant = add_active_merchant(&s, Category::Pharmacy);

    let result = s.allocation.try_redeem(&merchant, &0u32, &100i128);
    assert_eq!(result, Err(Ok(Error::EnvelopeExpired)));
}

#[test]
fn test_redeem_insufficient_balance_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);
    let merchant = add_active_merchant(&s, Category::Pharmacy);

    let result = s.allocation.try_redeem(&merchant, &0u32, &500i128);
    assert_eq!(result, Err(Ok(Error::InsufficientEnvelopeBalance)));
}

#[test]
fn test_redeem_envelope_not_found_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);
    let merchant = add_active_merchant(&s, Category::Pharmacy);

    let result = s.allocation.try_redeem(&merchant, &0u32, &1i128);
    assert_eq!(result, Err(Ok(Error::EnvelopeNotFound)));
}

#[test]
fn test_redeem_not_funded_fails() {
    let s = setup();
    let merchant = Address::generate(&s.env);
    let result = s.allocation.try_redeem(&merchant, &0u32, &1i128);
    assert_eq!(result, Err(Ok(Error::NotFunded)));
}

#[test]
fn test_redeem_wrong_caller_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::Pharmacy, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);
    let merchant = add_active_merchant(&s, Category::Pharmacy);

    let attacker = Address::generate(&s.env);
    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.allocation_id,
            fn_name: "redeem",
            args: (merchant.clone(), 0u32, 100i128).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    let result = s.allocation.try_redeem(&merchant, &0u32, &100i128);
    assert!(result.is_err());
}

#[test]
fn test_withdraw_free_success() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);

    let remaining = s.allocation.withdraw_free(&400i128);
    assert_eq!(remaining, 600);
    assert_eq!(s.token_client.balance(&s.receiver), 400);
}

#[test]
fn test_withdraw_free_insufficient_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);

    let result = s.allocation.try_withdraw_free(&1_001i128);
    assert_eq!(result, Err(Ok(Error::InsufficientFreeCash)));
}

#[test]
fn test_withdraw_free_wrong_caller_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);

    let attacker = Address::generate(&s.env);
    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.allocation_id,
            fn_name: "withdraw_free",
            args: (100i128,).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    let result = s.allocation.try_withdraw_free(&100i128);
    assert!(result.is_err());
}

#[test]
fn test_sweep_expired_moves_balance_to_free_cash_only_for_expired() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(
        &s.env,
        [
            (Category::School, 300i128, 100u64),
            (Category::Pharmacy, 100i128, 10_000_000u64),
        ],
    );
    s.allocation.fund(&envelopes, &600i128);

    s.env.ledger().set_timestamp(200); // past envelope 0's expiry, not envelope 1's

    let swept = s.allocation.sweep_expired();
    assert_eq!(swept, 300);
    assert_eq!(s.allocation.get_free_cash(), 900);

    let stored = s.allocation.get_envelopes();
    assert_eq!(stored.get(0).unwrap().balance, 0);
    assert_eq!(stored.get(1).unwrap().balance, 100);
}

#[test]
fn test_sweep_expired_not_funded_fails() {
    let s = setup();
    let result = s.allocation.try_sweep_expired();
    assert_eq!(result, Err(Ok(Error::NotFunded)));
}

#[test]
fn test_sweep_expired_is_permissionless() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::School, 300i128, 100u64)]);
    s.allocation.fund(&envelopes, &700i128);

    s.env.ledger().set_timestamp(200);

    // `setup()` calls mock_all_auths(), which would silently paper over a
    // missing require_auth. Replace it with an EMPTY authorized-invocation
    // list right before the call under test: if sweep_expired required
    // auth from anyone at all, this call would now fail.
    s.env.mock_auths(&[]);
    let swept = s.allocation.sweep_expired();
    assert_eq!(swept, 300);
}

#[test]
fn test_refund_within_window_success() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::School, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);

    s.env.ledger().set_timestamp(3_600); // 1h later, within the 24h window

    let total = s.allocation.refund();
    assert_eq!(total, 1_000);
    assert_eq!(s.token_client.balance(&s.sender), 1_000);
    assert!(s.allocation.is_refunded());
}

#[test]
fn test_refund_after_window_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::School, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);

    s.env.ledger().set_timestamp(24 * 60 * 60 + 1);

    let result = s.allocation.try_refund();
    assert_eq!(result, Err(Ok(Error::RefundWindowExpired)));
}

#[test]
fn test_refund_wrong_caller_fails() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = no_envelopes(&s.env);
    s.allocation.fund(&envelopes, &1_000i128);

    let attacker = Address::generate(&s.env);
    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.allocation_id,
            fn_name: "refund",
            args: ().into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    let result = s.allocation.try_refund();
    assert!(result.is_err());
}

#[test]
fn test_after_refund_further_mutations_fail() {
    let s = setup();
    s.asset_client.mint(&s.sender, &1_000);
    let envelopes = Vec::from_array(&s.env, [(Category::School, 400i128, 10_000_000u64)]);
    s.allocation.fund(&envelopes, &600i128);
    s.allocation.refund();

    let merchant = add_active_merchant(&s, Category::School);
    assert_eq!(
        s.allocation.try_redeem(&merchant, &0u32, &1i128),
        Err(Ok(Error::AlreadyRefunded))
    );
    assert_eq!(
        s.allocation.try_withdraw_free(&1i128),
        Err(Ok(Error::AlreadyRefunded))
    );
    assert_eq!(
        s.allocation.try_sweep_expired(),
        Err(Ok(Error::AlreadyRefunded))
    );
    assert_eq!(s.allocation.try_refund(), Err(Ok(Error::AlreadyRefunded)));
}
