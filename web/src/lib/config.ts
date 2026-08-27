// Cấu hình đọc từ NEXT_PUBLIC_* — xem web/.env.example.
//
// RPC_URL/NETWORK_PASSPHRASE có giá trị mặc định trỏ vào Testnet công khai
// nên app chạy được ngay cả khi chưa có .env.local. MERCHANT_REGISTRY_CONTRACT_ID/
// FACTORY_CONTRACT_ID thì không có giá trị mặc định hợp lý (phải là contract
// id thật đã deploy) nên chỉ throw khi thực sự có trang cần dùng tới nó,
// không throw ngay lúc import — tránh làm vỡ build/dev khi chưa cấu hình xong.

export const RPC_URL =
  process.env.NEXT_PUBLIC_RPC_URL ?? "https://soroban-testnet.stellar.org";

export const NETWORK_PASSPHRASE =
  process.env.NEXT_PUBLIC_NETWORK_PASSPHRASE ??
  "Test SDF Network ; September 2015";

export function getMerchantRegistryContractId(): string {
  const id = process.env.NEXT_PUBLIC_MERCHANT_REGISTRY_CONTRACT_ID;
  if (!id) {
    throw new Error(
      "Thiếu NEXT_PUBLIC_MERCHANT_REGISTRY_CONTRACT_ID — xem web/.env.example, deploy merchant_registry (xem .github/workflows/deploy-testnet.yml) rồi set biến này trong web/.env.local.",
    );
  }
  return id;
}

export function getFactoryContractId(): string {
  const id = process.env.NEXT_PUBLIC_FACTORY_CONTRACT_ID;
  if (!id) {
    throw new Error(
      "Thiếu NEXT_PUBLIC_FACTORY_CONTRACT_ID — xem web/.env.example, deploy factory (xem .github/workflows/deploy-testnet.yml) rồi set biến này trong web/.env.local.",
    );
  }
  return id;
}
