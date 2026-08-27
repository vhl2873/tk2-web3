#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal,
};

use crate::{Error, FactoryContract, FactoryContractClient};

// Deploy mechanics (success/duplicate-salt/distinct-address) and
// `list_allocations` pagination all need a REAL deployable wasm matching the
// (sender, receiver, merchant_registry, token) constructor of `allocation`,
// which does not exist until that contract is written. Those tests are
// added alongside `contracts/allocation` instead of here. Everything below
// exercises config/admin/error paths that don't need a real deploy.

struct Setup<'a> {
    env: Env,
    factory: FactoryContractClient<'a>,
    factory_id: Address,
    admin: Address,
    merchant_registry: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    let factory_id = env.register(FactoryContract, ());
    let factory = FactoryContractClient::new(&env, &factory_id);

    let admin = Address::generate(&env);
    let merchant_registry = Address::generate(&env);
    env.mock_all_auths();
    factory.init(&admin, &merchant_registry);

    Setup {
        env,
        factory,
        factory_id,
        admin,
        merchant_registry,
    }
}

#[test]
fn test_init_success() {
    let s = setup();
    assert_eq!(s.factory.get_admin(), s.admin);
    assert_eq!(s.factory.get_merchant_registry(), s.merchant_registry);
}

#[test]
fn test_init_double_init_fails() {
    let s = setup();
    let other_admin = Address::generate(&s.env);
    let other_registry = Address::generate(&s.env);
    let result = s.factory.try_init(&other_admin, &other_registry);
    assert_eq!(result, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn test_set_allocation_wasm_wrong_admin_fails() {
    let s = setup();
    let attacker = Address::generate(&s.env);
    let wasm_hash = BytesN::from_array(&s.env, &[7u8; 32]);

    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.factory_id,
            fn_name: "set_allocation_wasm",
            args: (wasm_hash.clone(),).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);

    let result = s.factory.try_set_allocation_wasm(&wasm_hash);
    assert!(result.is_err());
}

#[test]
fn test_set_allocation_wasm_success() {
    let s = setup();
    let wasm_hash = BytesN::from_array(&s.env, &[7u8; 32]);

    s.env.mock_all_auths();
    s.factory.set_allocation_wasm(&wasm_hash);

    assert_eq!(s.factory.get_allocation_wasm(), wasm_hash);
}

#[test]
fn test_deploy_allocation_wasm_not_set_fails() {
    let s = setup();
    let sender = Address::generate(&s.env);
    let receiver = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt = BytesN::from_array(&s.env, &[1u8; 32]);

    s.env.mock_all_auths();
    let result = s
        .factory
        .try_deploy_allocation(&sender, &receiver, &token, &salt);
    assert_eq!(result, Err(Ok(Error::AllocationWasmNotSet)));
}

#[test]
fn test_list_allocations_empty() {
    let s = setup();
    assert_eq!(s.factory.get_allocation_count(), 0);
    let page = s.factory.list_allocations(&0, &10);
    assert_eq!(page.len(), 0);
}
