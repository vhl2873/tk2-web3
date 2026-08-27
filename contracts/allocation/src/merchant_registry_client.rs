use soroban_sdk::{contractclient, Address, Env};

use shared::Category;

/// Minimal interface of `merchant_registry` that `allocation` needs to call
/// into, declared locally instead of depending on the `merchant_registry`
/// crate directly.
///
/// Reason (same as `contracts/factory`'s old `registry_client.rs`): the
/// `merchant_registry` crate is itself `#[contract]`/`#[contractimpl]`, i.e.
/// it generates its own "extern C" exports for wasm (`init`, `add_merchant`,
/// ...). If `allocation` depended on that crate directly to get a client,
/// those exports would get linked into `allocation`'s own wasm binary — and
/// since `allocation` has its own differently-shaped exports too, the
/// linker would trip over duplicate/incompatible symbols.
///
/// `#[contractclient]` avoids this: it only generates Rust code to CALL
/// another contract (via `env.invoke_contract` under the hood), no exports
/// of its own — safe to use in a real wasm build.
#[contractclient(name = "MerchantRegistryClient")]
#[allow(dead_code)]
pub trait MerchantRegistryInterface {
    fn verify_merchant(env: Env, merchant: Address, category: Category) -> bool;
}
