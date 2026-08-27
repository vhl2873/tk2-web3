#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal,
};

use crate::{Error, RegistryContract, RegistryContractClient};

fn setup<'a>() -> (Env, RegistryContractClient<'a>, Address) {
    let env = Env::default();
    let contract_id = env.register(RegistryContract, ());
    let client = RegistryContractClient::new(&env, &contract_id);
    (env, client, contract_id)
}

fn init_with_admin<'a>(env: &Env, client: &RegistryContractClient<'a>) -> Address {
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
fn test_set_campaign_wasm_wrong_admin_fails() {
    let (env, client, contract_id) = setup();
    init_with_admin(&env, &client);
    let attacker = Address::generate(&env);
    let wasm_hash = BytesN::from_array(&env, &[7u8; 32]);

    env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "set_campaign_wasm",
            args: (wasm_hash.clone(),).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    let result = client.try_set_campaign_wasm(&wasm_hash);
    assert!(result.is_err());
}

#[test]
fn test_set_campaign_wasm_success() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);
    let wasm_hash = BytesN::from_array(&env, &[7u8; 32]);

    env.mock_all_auths();
    client.set_campaign_wasm(&wasm_hash);

    assert_eq!(client.get_campaign_wasm(), wasm_hash);
}

#[test]
fn test_register_campaign_wrong_caller_fails() {
    let (env, client, contract_id) = setup();
    init_with_admin(&env, &client);
    let factory = Address::generate(&env);
    env.mock_all_auths();
    client.set_factory(&factory);

    let impostor = Address::generate(&env);
    let campaign_addr = Address::generate(&env);
    let creator = Address::generate(&env);

    env.mock_auths(&[MockAuth {
        address: &impostor,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "register_campaign",
            args: (campaign_addr.clone(), creator.clone()).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    let result = client.try_register_campaign(&campaign_addr, &creator);
    assert!(result.is_err());
    assert_eq!(client.get_campaign_count(), 0);
}

#[test]
fn test_register_campaign_success_and_get_count() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);
    let factory = Address::generate(&env);
    env.mock_all_auths();
    client.set_factory(&factory);

    let campaign_addr = Address::generate(&env);
    let creator = Address::generate(&env);
    client.register_campaign(&campaign_addr, &creator);

    assert_eq!(client.get_campaign_count(), 1);
    let page = client.list_campaigns(&0, &10);
    assert_eq!(page.len(), 1);
    let info = page.get(0).unwrap();
    assert_eq!(info.address, campaign_addr);
    assert_eq!(info.creator, creator);
}

#[test]
fn test_list_campaigns_pagination_boundary() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);
    let factory = Address::generate(&env);
    env.mock_all_auths();
    client.set_factory(&factory);

    // Đăng ký nhiều hơn MAX_PAGE_SIZE (50) campaign để test clamp.
    for _ in 0..60 {
        let campaign_addr = Address::generate(&env);
        let creator = Address::generate(&env);
        client.register_campaign(&campaign_addr, &creator);
    }
    assert_eq!(client.get_campaign_count(), 60);

    // limit > MAX_PAGE_SIZE bị clamp còn đúng 50 phần tử.
    let page = client.list_campaigns(&0, &1000);
    assert_eq!(page.len(), 50);

    // start >= count -> Vec rỗng, không panic.
    let empty_page = client.list_campaigns(&60, &10);
    assert_eq!(empty_page.len(), 0);

    let out_of_range_page = client.list_campaigns(&1000, &10);
    assert_eq!(out_of_range_page.len(), 0);

    // Trang cuối chỉ còn 10 phần tử (60 - 50).
    let last_page = client.list_campaigns(&50, &50);
    assert_eq!(last_page.len(), 10);
}

#[test]
fn test_list_campaigns_empty_registry() {
    let (env, client, _) = setup();
    init_with_admin(&env, &client);

    let page = client.list_campaigns(&0, &10);
    assert_eq!(page.len(), 0);
}
