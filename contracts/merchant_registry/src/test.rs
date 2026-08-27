#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    Address, Env, IntoVal,
};

use shared::Category;

use crate::{
    Error, MerchantRegistryContract, MerchantRegistryContractClient, MERCHANT_TIMELOCK_SECS,
};

fn setup<'a>() -> (Env, MerchantRegistryContractClient<'a>, Address) {
    let env = Env::default();
    let contract_id = env.register(MerchantRegistryContract, ());
    let client = MerchantRegistryContractClient::new(&env, &contract_id);
    (env, client, contract_id)
}

fn init_with_admin<'a>(env: &Env, client: &MerchantRegistryContractClient<'a>) -> Address {
    let admin = Address::generate(env);
    env.mock_all_auths();
    client.init(&admin);
    admin
}

#[test]
fn test_init_success() {
    let (env, client, _) = setup();
    let admin = init_with_admin(&env, &client);
    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_init_double_init_fails() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let other_admin = Address::generate(&env);
    let result = client.try_init(&other_admin);
    assert_eq!(result, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn test_add_merchant_wrong_admin_fails() {
    let (env, client, contract_id) = setup();
    init_with_admin(&env, &client);

    let attacker = Address::generate(&env);
    let merchant = Address::generate(&env);

    env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "add_merchant",
            args: (merchant.clone(), Category::School).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    let result = client.try_add_merchant(&merchant, &Category::School);
    assert!(result.is_err());
    assert_eq!(client.get_merchant_count(), 0);
}

#[test]
fn test_add_merchant_success_but_inactive_before_timelock() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::Pharmacy);

    assert_eq!(client.get_merchant_count(), 1);
    let info = client.get_merchant(&merchant);
    assert_eq!(info.category, Category::Pharmacy);
    assert!(!info.active);

    // Still inactive: not verifiable yet even with the right category.
    assert!(!client.verify_merchant(&merchant, &Category::Pharmacy));
}

#[test]
fn test_add_merchant_duplicate_fails() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::School);

    let result = client.try_add_merchant(&merchant, &Category::Pharmacy);
    assert_eq!(result, Err(Ok(Error::MerchantAlreadyRegistered)));
}

#[test]
fn test_verify_merchant_true_after_timelock_with_matching_category() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::Clinic);

    env.ledger().set_timestamp(MERCHANT_TIMELOCK_SECS);
    assert!(client.verify_merchant(&merchant, &Category::Clinic));
    assert!(client.get_merchant(&merchant).active);
}

#[test]
fn test_verify_merchant_false_with_wrong_category() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::Clinic);

    env.ledger().set_timestamp(MERCHANT_TIMELOCK_SECS);
    assert!(!client.verify_merchant(&merchant, &Category::School));
}

#[test]
fn test_verify_merchant_false_for_unknown_address() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let stranger = Address::generate(&env);
    assert!(!client.verify_merchant(&stranger, &Category::School));
}

#[test]
fn test_revoke_merchant_wrong_admin_fails() {
    let (env, client, contract_id) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::School);

    let attacker = Address::generate(&env);
    env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "revoke_merchant",
            args: (merchant.clone(),).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    let result = client.try_revoke_merchant(&merchant);
    assert!(result.is_err());
}

#[test]
fn test_revoke_unknown_merchant_fails() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let stranger = Address::generate(&env);
    env.mock_all_auths();
    let result = client.try_revoke_merchant(&stranger);
    assert_eq!(result, Err(Ok(Error::MerchantNotFound)));
}

#[test]
fn test_revoke_merchant_blocks_verification_even_past_timelock() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let merchant = Address::generate(&env);
    env.mock_all_auths();
    client.add_merchant(&merchant, &Category::Pharmacy);
    client.revoke_merchant(&merchant);

    env.ledger().set_timestamp(MERCHANT_TIMELOCK_SECS);
    assert!(!client.verify_merchant(&merchant, &Category::Pharmacy));
    assert!(!client.get_merchant(&merchant).active);
}

#[test]
fn test_get_merchant_unknown_fails() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let stranger = Address::generate(&env);
    let result = client.try_get_merchant(&stranger);
    assert_eq!(result, Err(Ok(Error::MerchantNotFound)));
}

#[test]
fn test_list_merchants_empty_registry() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let page = client.list_merchants(&0, &10);
    assert_eq!(page.len(), 0);
}

#[test]
fn test_list_merchants_pagination_boundary() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    env.mock_all_auths();
    for _ in 0..60 {
        let merchant = Address::generate(&env);
        client.add_merchant(&merchant, &Category::School);
    }
    assert_eq!(client.get_merchant_count(), 60);

    // limit > MAX_PAGE_SIZE bị clamp còn đúng 50 phần tử.
    let page = client.list_merchants(&0, &1000);
    assert_eq!(page.len(), 50);

    // start >= count -> Vec rỗng, không panic.
    let empty_page = client.list_merchants(&60, &10);
    assert_eq!(empty_page.len(), 0);

    let out_of_range_page = client.list_merchants(&1000, &10);
    assert_eq!(out_of_range_page.len(), 0);

    // Trang cuối chỉ còn 10 phần tử (60 - 50).
    let last_page = client.list_merchants(&50, &50);
    assert_eq!(last_page.len(), 10);
}

#[test]
fn test_list_merchants_reflects_active_and_revoked_state() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    env.mock_all_auths();
    // Added at t=0: by t=MERCHANT_TIMELOCK_SECS its timelock has fully elapsed.
    let past_timelock = Address::generate(&env);
    client.add_merchant(&past_timelock, &Category::Pharmacy);

    env.ledger().set_timestamp(MERCHANT_TIMELOCK_SECS);

    // Added at t=MERCHANT_TIMELOCK_SECS: at the same `now` its own timelock
    // has just started, so it must still read as inactive.
    let still_locked = Address::generate(&env);
    client.add_merchant(&still_locked, &Category::School);

    let revoked = Address::generate(&env);
    client.add_merchant(&revoked, &Category::Clinic);
    client.revoke_merchant(&revoked);

    let page = client.list_merchants(&0, &10);
    assert_eq!(page.len(), 3);
    let by_address = |addr: &Address| page.iter().find(|m| &m.address == addr).unwrap();

    assert!(by_address(&past_timelock).active);
    assert!(!by_address(&still_locked).active);
    assert!(!by_address(&revoked).active);
}
