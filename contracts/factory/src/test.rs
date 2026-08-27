#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal,
};

use registry::{RegistryContract, RegistryContractClient};

use crate::{Error, FactoryContract, FactoryContractClient};

// Wasm THẬT của campaign, build trước bằng:
//   cargo build --release --target wasm32v1-none -p campaign
mod campaign_wasm {
    soroban_sdk::contractimport!(file = "../../target/wasm32v1-none/release/campaign.wasm");
}

struct TestSetup<'a> {
    env: Env,
    factory: FactoryContractClient<'a>,
    factory_id: Address,
    registry: RegistryContractClient<'a>,
    registry_id: Address,
}

fn setup<'a>() -> TestSetup<'a> {
    let env = Env::default();

    let registry_id = env.register(RegistryContract, ());
    let registry = RegistryContractClient::new(&env, &registry_id);

    let factory_id = env.register(FactoryContract, ());
    let factory = FactoryContractClient::new(&env, &factory_id);

    let admin = Address::generate(&env);
    env.mock_all_auths();
    registry.init(&admin);
    registry.set_factory(&factory_id);
    factory.init(&registry_id);

    TestSetup {
        env,
        factory,
        factory_id,
        registry,
        registry_id,
    }
}

#[test]
fn test_init_success() {
    let s = setup();
    assert_eq!(s.factory.get_registry(), s.registry_id);
}

#[test]
fn test_init_double_init_fails() {
    let s = setup();
    let other_registry = Address::generate(&s.env);
    let result = s.factory.try_init(&other_registry);
    assert_eq!(result, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn test_deploy_campaign_wasm_not_set_fails() {
    let s = setup();
    let creator = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt = BytesN::from_array(&s.env, &[1u8; 32]);

    s.env.mock_all_auths();
    let result =
        s.factory
            .try_deploy_campaign(&creator, &token, &1000i128, &2_000_000_000u64, &salt);
    assert_eq!(result, Err(Ok(Error::CampaignWasmNotSet)));
}

#[test]
fn test_deploy_campaign_success_registers_in_real_registry() {
    let s = setup();

    let wasm_hash = s.env.deployer().upload_contract_wasm(campaign_wasm::WASM);
    s.env.mock_all_auths();
    s.registry.set_campaign_wasm(&wasm_hash);

    let creator = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let goal: i128 = 5_000_000;
    let deadline: u64 = 1_900_000_000;
    let salt = BytesN::from_array(&s.env, &[2u8; 32]);

    // Chỉ mock auth cho `creator`, KHÔNG mock cho địa chỉ factory. Nếu
    // registry.register_campaign() (bên trong deploy_campaign) vẫn thành
    // công, điều đó chứng minh factory→registry tự auth qua call-stack
    // thật của Soroban chứ không phải nhờ auth bị mock toàn bộ.
    s.env.mock_auths(&[MockAuth {
        address: &creator,
        invoke: &MockAuthInvoke {
            contract: &s.factory_id,
            fn_name: "deploy_campaign",
            args: (creator.clone(), token.clone(), goal, deadline, salt.clone()).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);

    let campaign_addr = s
        .factory
        .deploy_campaign(&creator, &token, &goal, &deadline, &salt);

    // Đăng ký thật trong registry — chứng minh hai contract nói chuyện được.
    assert_eq!(s.registry.get_campaign_count(), 1);
    let page = s.registry.list_campaigns(&0, &10);
    let info = page.get(0).unwrap();
    assert_eq!(info.address, campaign_addr);
    assert_eq!(info.creator, creator);

    // Campaign vừa deploy có state đúng như tham số đã truyền vào.
    let campaign_client = campaign_wasm::Client::new(&s.env, &campaign_addr);
    assert_eq!(campaign_client.get_creator(), creator);
    assert_eq!(campaign_client.get_token(), token);
    assert_eq!(campaign_client.get_goal(), goal);
    assert_eq!(campaign_client.get_deadline(), deadline);
}

#[test]
fn test_deploy_campaign_duplicate_salt_fails() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(campaign_wasm::WASM);
    s.env.mock_all_auths();
    s.registry.set_campaign_wasm(&wasm_hash);

    let creator = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt = BytesN::from_array(&s.env, &[3u8; 32]);

    s.factory
        .deploy_campaign(&creator, &token, &1000i128, &111u64, &salt);

    // Deploy lại với đúng salt X (dù tham số khác) phải thất bại vì địa chỉ
    // xác định trước đã tồn tại — host tự chặn, factory không cần tự quản
    // lý danh sách salt đã dùng.
    let other_creator = Address::generate(&s.env);
    let result = s
        .factory
        .try_deploy_campaign(&other_creator, &token, &2000i128, &222u64, &salt);
    assert!(result.is_err());

    // Lần deploy thứ 2 thất bại trước khi register nên registry vẫn chỉ có 1.
    assert_eq!(s.registry.get_campaign_count(), 1);
}

#[test]
fn test_deploy_campaign_different_salts_produce_distinct_addresses() {
    let s = setup();
    let wasm_hash = s.env.deployer().upload_contract_wasm(campaign_wasm::WASM);
    s.env.mock_all_auths();
    s.registry.set_campaign_wasm(&wasm_hash);

    let creator = Address::generate(&s.env);
    let token = Address::generate(&s.env);
    let salt_a = BytesN::from_array(&s.env, &[4u8; 32]);
    let salt_b = BytesN::from_array(&s.env, &[5u8; 32]);

    let addr_a = s
        .factory
        .deploy_campaign(&creator, &token, &1000i128, &111u64, &salt_a);
    let addr_b = s
        .factory
        .deploy_campaign(&creator, &token, &1000i128, &111u64, &salt_b);

    assert_ne!(addr_a, addr_b);
    assert_eq!(s.registry.get_campaign_count(), 2);
}
