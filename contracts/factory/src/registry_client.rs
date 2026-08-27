use soroban_sdk::{contractclient, Address, BytesN, Env};

/// Interface tối thiểu của `registry` mà `factory` cần gọi, khai báo lại ở
/// đây thay vì phụ thuộc thẳng vào crate `registry` trong bản build wasm.
///
/// Lý do: crate `registry` cũng có `#[contract]`/`#[contractimpl]`, tức là
/// tự nó sinh ra các hàm export "extern C" cho wasm (`init`, `register_campaign`...).
/// Nếu factory phụ thuộc trực tiếp vào crate đó để lấy `RegistryContractClient`,
/// khi build factory ra wasm, các export đó của registry sẽ bị linker gộp
/// chung vào file wasm của factory — và vì factory cũng có hàm `init` của
/// riêng mình, linker báo lỗi trùng symbol "init".
///
/// `#[contractclient]` giải quyết việc này: nó chỉ sinh code Rust để GỌI
/// sang contract khác (qua `env.invoke_contract` bên dưới), không sinh bất
/// kỳ export nào — nên an toàn để dùng trong bản build wasm thật.
#[contractclient(name = "RegistryClient")]
#[allow(dead_code)] // trait chỉ dùng để sinh RegistryClient qua macro, không gọi trực tiếp
pub trait RegistryInterface {
    fn get_campaign_wasm(env: Env) -> BytesN<32>;
    fn register_campaign(env: Env, campaign_addr: Address, creator: Address);
}
