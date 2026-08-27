#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    token, Address, Env, IntoVal,
};

use crate::{CampaignContract, CampaignContractClient, Error, State};

const GOAL: i128 = 1_000;
const DEADLINE: u64 = 1_000_000;

struct Setup<'a> {
    env: Env,
    campaign: CampaignContractClient<'a>,
    campaign_id: Address,
    creator: Address,
    token_client: token::Client<'a>,
    asset_client: token::StellarAssetClient<'a>,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_address = sac.address();
    let token_client = token::Client::new(&env, &token_address);
    let asset_client = token::StellarAssetClient::new(&env, &token_address);

    let creator = Address::generate(&env);
    let campaign_id = env.register(
        CampaignContract,
        (creator.clone(), token_address.clone(), GOAL, DEADLINE),
    );
    let campaign = CampaignContractClient::new(&env, &campaign_id);

    Setup {
        env,
        campaign,
        campaign_id,
        creator,
        token_client,
        asset_client,
    }
}

#[test]
fn test_constructor_stores_state() {
    let env = Env::default();
    let creator = Address::generate(&env);
    let token = Address::generate(&env);
    let goal: i128 = 1_000_000;
    let deadline: u64 = 1_800_000_000;

    let contract_id = env.register(
        CampaignContract,
        (creator.clone(), token.clone(), goal, deadline),
    );
    let client = CampaignContractClient::new(&env, &contract_id);

    assert_eq!(client.get_creator(), creator);
    assert_eq!(client.get_token(), token);
    assert_eq!(client.get_goal(), goal);
    assert_eq!(client.get_deadline(), deadline);
}

#[test]
fn test_two_instances_have_independent_state() {
    let env = Env::default();
    let creator_a = Address::generate(&env);
    let creator_b = Address::generate(&env);
    let token = Address::generate(&env);

    let contract_a = env.register(
        CampaignContract,
        (creator_a.clone(), token.clone(), 100i128, 1u64),
    );
    let contract_b = env.register(
        CampaignContract,
        (creator_b.clone(), token.clone(), 200i128, 2u64),
    );

    let client_a = CampaignContractClient::new(&env, &contract_a);
    let client_b = CampaignContractClient::new(&env, &contract_b);

    assert_eq!(client_a.get_creator(), creator_a);
    assert_eq!(client_b.get_creator(), creator_b);
    assert_eq!(client_a.get_goal(), 100);
    assert_eq!(client_b.get_goal(), 200);
}

#[test]
fn test_contribute_success_updates_state() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &500);

    s.campaign.contribute(&contributor, &100);

    assert_eq!(s.campaign.get_total_raised(), 100);
    assert_eq!(s.campaign.get_contribution(&contributor), 100);
    assert_eq!(s.token_client.balance(&s.campaign_id), 100);
    assert_eq!(s.token_client.balance(&contributor), 400);
    assert_eq!(s.campaign.get_state(), State::Active);
}

#[test]
fn test_contribute_negative_amount_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);

    let result = s.campaign.try_contribute(&contributor, &-1);

    assert_eq!(result, Err(Ok(Error::InvalidAmount)));
    assert_eq!(s.campaign.get_total_raised(), 0);
}

#[test]
fn test_contribute_zero_amount_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);

    let result = s.campaign.try_contribute(&contributor, &0);

    assert_eq!(result, Err(Ok(Error::InvalidAmount)));
}

#[test]
fn test_contribute_after_deadline_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &500);

    s.env.ledger().set_timestamp(DEADLINE);

    let result = s.campaign.try_contribute(&contributor, &100);
    assert_eq!(result, Err(Ok(Error::NotActive)));
}

#[test]
fn test_contribute_at_last_valid_second() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &500);

    s.env.ledger().set_timestamp(DEADLINE - 1);

    s.campaign.contribute(&contributor, &100);
    assert_eq!(s.campaign.get_total_raised(), 100);
}

#[test]
fn test_refund_when_still_active_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &500);
    s.campaign.contribute(&contributor, &100);

    let result = s.campaign.try_refund(&contributor);
    assert_eq!(result, Err(Ok(Error::NotFailed)));
}

#[test]
fn test_refund_when_successful_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &GOAL);
    s.campaign.contribute(&contributor, &GOAL);

    s.env.ledger().set_timestamp(DEADLINE);
    assert_eq!(s.campaign.get_state(), State::Successful);

    let result = s.campaign.try_refund(&contributor);
    assert_eq!(result, Err(Ok(Error::NotFailed)));
}

#[test]
fn test_refund_success_when_failed() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &500);
    s.campaign.contribute(&contributor, &100); // < GOAL

    s.env.ledger().set_timestamp(DEADLINE);
    assert_eq!(s.campaign.get_state(), State::Failed);

    s.campaign.refund(&contributor);

    assert_eq!(s.campaign.get_contribution(&contributor), 0);
    assert_eq!(s.token_client.balance(&contributor), 500);
    assert_eq!(s.token_client.balance(&s.campaign_id), 0);

    let result = s.campaign.try_refund(&contributor);
    assert_eq!(result, Err(Ok(Error::NothingToRefund)));
}

#[test]
fn test_claim_when_not_successful_fails() {
    let s = setup();
    let result = s.campaign.try_claim();
    assert_eq!(result, Err(Ok(Error::NotSuccessful)));
}

#[test]
fn test_claim_by_non_owner_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &GOAL);
    s.campaign.contribute(&contributor, &GOAL);

    s.env.ledger().set_timestamp(DEADLINE);
    assert_eq!(s.campaign.get_state(), State::Successful);

    // Chỉ mock auth cho `impostor`, KHÔNG mock cho `creator` thật -> hàm
    // claim() đọc creator từ storage và require_auth trên đó phải fail.
    let impostor = Address::generate(&s.env);
    s.env.mock_auths(&[MockAuth {
        address: &impostor,
        invoke: &MockAuthInvoke {
            contract: &s.campaign_id,
            fn_name: "claim",
            args: ().into_val(&s.env),
            sub_invokes: &[],
        },
    }]);

    let result = s.campaign.try_claim();
    assert!(result.is_err());
    assert!(!s.campaign.is_claimed());
}

#[test]
fn test_claim_success_by_owner() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &GOAL);
    s.campaign.contribute(&contributor, &GOAL);

    s.env.ledger().set_timestamp(DEADLINE);

    s.campaign.claim();

    assert!(s.campaign.is_claimed());
    assert_eq!(s.token_client.balance(&s.creator), GOAL);
    assert_eq!(s.token_client.balance(&s.campaign_id), 0);
}

#[test]
fn test_claim_twice_fails() {
    let s = setup();
    let contributor = Address::generate(&s.env);
    s.asset_client.mint(&contributor, &GOAL);
    s.campaign.contribute(&contributor, &GOAL);

    s.env.ledger().set_timestamp(DEADLINE);

    s.campaign.claim();
    let result = s.campaign.try_claim();
    assert_eq!(result, Err(Ok(Error::AlreadyClaimed)));
}
