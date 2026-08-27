#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal,
};

use crate::{Error, FactoryContract, FactoryContractClient};

// Real wasm of `allocation`, built first via:
//   cargo build --release --target wasm32v1-none -p allocation
mod allocation_wasm {
    soroban_sdk::contractimport!(file = "../../target/wasm32v1-none/release/allocation.wasm");
}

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

#[test]
fn test_deploy_allocation_success_wires_up_constructor_and_history() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(allocation_wasm::WASM);
    s.env.mock_all_auths();
    s.factory.set_allocation_wasm(&wasm_hash);

    let sender = Address::generate(&s.env);
    let receiver = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt = BytesN::from_array(&s.env, &[2u8; 32]);

    // Chỉ mock auth cho `sender`, KHÔNG mock cho địa chỉ factory — nếu
    // deploy vẫn thành công, điều đó chứng minh factory tự đứng ra deploy
    // qua call-stack thật của Soroban chứ không phải nhờ auth bị mock toàn bộ.
    s.env.mock_auths(&[MockAuth {
        address: &sender,
        invoke: &MockAuthInvoke {
            contract: &s.factory_id,
            fn_name: "deploy_allocation",
            args: (
                sender.clone(),
                receiver.clone(),
                token.clone(),
                salt.clone(),
            )
                .into_val(&s.env),
            sub_invokes: &[],
        },
    }]);

    let allocation_addr = s
        .factory
        .deploy_allocation(&sender, &receiver, &token, &salt);

    assert_eq!(s.factory.get_allocation_count(), 1);
    let page = s.factory.list_allocations(&0, &10);
    let info = page.get(0).unwrap();
    assert_eq!(info.address, allocation_addr);
    assert_eq!(info.sender, sender);
    assert_eq!(info.receiver, receiver);

    // Allocation vừa deploy có state đúng như tham số factory đã truyền —
    // chứng minh constructor (sender, receiver, merchant_registry, token)
    // được nối dây đúng thứ tự.
    let allocation_client = allocation_wasm::Client::new(&s.env, &allocation_addr);
    assert_eq!(allocation_client.get_sender(), sender);
    assert_eq!(allocation_client.get_receiver(), receiver);
    assert_eq!(allocation_client.get_registry(), s.merchant_registry);
    assert_eq!(allocation_client.get_token(), token);
}

#[test]
fn test_deploy_allocation_duplicate_salt_fails() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(allocation_wasm::WASM);
    s.env.mock_all_auths();
    s.factory.set_allocation_wasm(&wasm_hash);

    let sender = Address::generate(&s.env);
    let receiver = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt = BytesN::from_array(&s.env, &[3u8; 32]);

    s.factory
        .deploy_allocation(&sender, &receiver, &token, &salt);

    // Deploy lại với đúng salt (dù tham số khác) phải thất bại vì địa chỉ
    // xác định trước đã tồn tại — host tự chặn, factory không cần tự quản
    // lý danh sách salt đã dùng.
    let other_receiver = Address::generate(&s.env);
    let result = s
        .factory
        .try_deploy_allocation(&sender, &other_receiver, &token, &salt);
    assert!(result.is_err());
    assert_eq!(s.factory.get_allocation_count(), 1);
}

#[test]
fn test_deploy_allocation_different_salts_produce_distinct_addresses() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(allocation_wasm::WASM);
    s.env.mock_all_auths();
    s.factory.set_allocation_wasm(&wasm_hash);

    let sender = Address::generate(&s.env);
    let receiver = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt_a = BytesN::from_array(&s.env, &[4u8; 32]);
    let salt_b = BytesN::from_array(&s.env, &[5u8; 32]);

    let addr_a = s
        .factory
        .deploy_allocation(&sender, &receiver, &token, &salt_a);
    let addr_b = s
        .factory
        .deploy_allocation(&sender, &receiver, &token, &salt_b);

    assert_ne!(addr_a, addr_b);
    assert_eq!(s.factory.get_allocation_count(), 2);
}

#[test]
fn test_list_allocations_pagination_boundary() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(allocation_wasm::WASM);
    s.env.mock_all_auths();
    s.factory.set_allocation_wasm(&wasm_hash);

    let receiver = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    for i in 0..60u8 {
        let sender = Address::generate(&s.env);
        let salt = BytesN::from_array(&s.env, &[i; 32]);
        s.factory
            .deploy_allocation(&sender, &receiver, &token, &salt);
    }
    assert_eq!(s.factory.get_allocation_count(), 60);

    // limit > MAX_PAGE_SIZE bị clamp còn đúng 50 phần tử.
    let page = s.factory.list_allocations(&0, &1000);
    assert_eq!(page.len(), 50);

    // start >= count -> Vec rỗng, không panic.
    let empty_page = s.factory.list_allocations(&60, &10);
    assert_eq!(empty_page.len(), 0);

    // Trang cuối chỉ còn 10 phần tử (60 - 50).
    let last_page = s.factory.list_allocations(&50, &50);
    assert_eq!(last_page.len(), 10);
}
