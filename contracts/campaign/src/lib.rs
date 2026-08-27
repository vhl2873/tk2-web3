#![no_std]

mod error;
mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractevent, contractimpl, contracttype, token, Address, Env};

pub use error::Error;

/// Sự kiện phát ra khi có người đóng góp. Topic có cấu trúc: (`"contrib"`,
/// địa chỉ contributor) — cho phép filter theo loại sự kiện lẫn theo người.
#[contractevent(topics = ["contrib"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContribEvent {
    #[topic]
    pub contributor: Address,
    pub amount: i128,
}

/// Sự kiện phát ra khi hoàn tiền. Topic: (`"refund"`, địa chỉ contributor).
#[contractevent(topics = ["refund"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundEvent {
    #[topic]
    pub contributor: Address,
    pub amount: i128,
}

/// Sự kiện phát ra khi creator rút quỹ. Topic: (`"claim"`, địa chỉ creator).
#[contractevent(topics = ["claim"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimEvent {
    #[topic]
    pub creator: Address,
    pub amount: i128,
}

/// Máy trạng thái của một campaign. State KHÔNG lưu trong storage — luôn
/// được tính lại (derive) từ (ledger timestamp, total_raised, goal, deadline)
/// mỗi lần gọi hàm, nên không có nguy cơ quên đồng bộ.
///
/// ```text
///                          now < deadline
///                     ┌───────────────────┐
///                     │                   │
///                     ▼                   │
///               ┌───────────┐             │
///    deploy ──► │  Active   │─────────────┘
///               └─────┬─────┘
///                      │ now >= deadline
///                      │
///            ┌─────────┴─────────┐
///            │                   │
///   total_raised >= goal   total_raised < goal
///            │                   │
///            ▼                   ▼
///      ┌────────────┐      ┌──────────┐
///      │ Successful │      │  Failed  │
///      └─────┬──────┘      └────┬─────┘
///            │                  │
///            ▼                  ▼
///     claim() — 1 lần,   refund() — từng
///     chỉ creator         contributor, theo
///                         đúng phần đã góp
/// ```
/// `contribute()` chỉ hợp lệ ở Active. `refund()` chỉ hợp lệ ở Failed.
/// `claim()` chỉ hợp lệ ở Successful.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    Active,
    Successful,
    Failed,
}

fn compute_state(env: &Env) -> State {
    let deadline = storage::get_deadline(env);
    if env.ledger().timestamp() < deadline {
        return State::Active;
    }
    if storage::get_total_raised(env) >= storage::get_goal(env) {
        State::Successful
    } else {
        State::Failed
    }
}

#[contract]
pub struct CampaignContract;

#[contractimpl]
impl CampaignContract {
    /// Constructor tối thiểu, được `factory` gọi qua `deploy_v2` khi tạo
    /// campaign mới.
    pub fn __constructor(env: Env, creator: Address, token: Address, goal: i128, deadline: u64) {
        storage::set_creator(&env, &creator);
        storage::set_token(&env, &token);
        storage::set_goal(&env, goal);
        storage::set_deadline(&env, deadline);
    }

    pub fn get_creator(env: Env) -> Address {
        storage::get_creator(&env)
    }

    pub fn get_token(env: Env) -> Address {
        storage::get_token(&env)
    }

    pub fn get_goal(env: Env) -> i128 {
        storage::get_goal(&env)
    }

    pub fn get_deadline(env: Env) -> u64 {
        storage::get_deadline(&env)
    }

    pub fn get_state(env: Env) -> State {
        compute_state(&env)
    }

    pub fn get_total_raised(env: Env) -> i128 {
        storage::get_total_raised(&env)
    }

    pub fn get_contribution(env: Env, who: Address) -> i128 {
        storage::get_contribution(&env, &who)
    }

    pub fn is_claimed(env: Env) -> bool {
        storage::is_claimed(&env)
    }

    /// Đóng góp `amount` token vào campaign. Chỉ hợp lệ khi Active.
    pub fn contribute(env: Env, contributor: Address, amount: i128) -> Result<(), Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if compute_state(&env) != State::Active {
            return Err(Error::NotActive);
        }
        contributor.require_auth();

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &contributor,
            env.current_contract_address(),
            &amount,
        );

        let prev = storage::get_contribution(&env, &contributor);
        storage::set_contribution(&env, &contributor, prev + amount);
        storage::add_total_raised(&env, amount);

        ContribEvent {
            contributor,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Hoàn tiền phần đã góp của `contributor`. Chỉ hợp lệ khi Failed.
    /// Reset contribution về 0 TRƯỚC khi transfer để chống refund kép.
    pub fn refund(env: Env, contributor: Address) -> Result<(), Error> {
        if compute_state(&env) != State::Failed {
            return Err(Error::NotFailed);
        }
        contributor.require_auth();

        let amount = storage::get_contribution(&env, &contributor);
        if amount <= 0 {
            return Err(Error::NothingToRefund);
        }
        storage::set_contribution(&env, &contributor, 0);

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &env.current_contract_address(),
            contributor.clone(),
            &amount,
        );

        RefundEvent {
            contributor,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Creator rút toàn bộ quỹ. Chỉ hợp lệ khi Successful, chỉ gọi được 1 lần.
    /// Không nhận tham số "caller" — đọc creator từ storage rồi require_auth
    /// trực tiếp trên đó, nên ai không phải creator gọi sẽ fail ở bước này.
    pub fn claim(env: Env) -> Result<(), Error> {
        if compute_state(&env) != State::Successful {
            return Err(Error::NotSuccessful);
        }
        if storage::is_claimed(&env) {
            return Err(Error::AlreadyClaimed);
        }
        let creator = storage::get_creator(&env);
        creator.require_auth();

        let total = storage::get_total_raised(&env);
        storage::set_claimed(&env);

        let token_addr = storage::get_token(&env);
        token::Client::new(&env, &token_addr).transfer(
            &env.current_contract_address(),
            creator.clone(),
            &total,
        );

        ClaimEvent {
            creator,
            amount: total,
        }
        .publish(&env);
        Ok(())
    }
}
