import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL, getMerchantRegistryContractId } from "./config";

// Category là enum không mang dữ liệu (School/Pharmacy/Clinic) trong
// contracts/shared. Với contract.Client (dựa trên contract spec), một
// SCSpecUdtUnionV0 có case rỗng như vậy decode/encode thành object
// { tag: "School" | "Pharmacy" | "Clinic" } — đã xác nhận từ chính source
// @stellar/stellar-sdk/lib/cjs/contract/spec.js (nativeToUnion/unionToNative
// đọc/ghi qua field `tag`), không phải suy đoán.
export type Category = "School" | "Pharmacy" | "Clinic";

export interface CategoryTag {
  tag: Category;
}

export function toCategoryArg(category: Category): CategoryTag {
  return { tag: category };
}

// Khớp MerchantInfo trong contracts/shared/src/lib.rs. Struct #[contracttype]
// (không phải tuple-struct) decode thành object JS field-name khớp tên field
// Rust — cùng quy ước đã dùng cho CampaignInfo trước đây.
export interface MerchantInfo {
  address: string;
  category: CategoryTag;
  active: boolean;
  added_at: bigint;
}

interface MerchantRegistryContractMethods {
  list_merchants: (args: {
    start: number;
    limit: number;
  }) => Promise<{ result: MerchantInfo[] }>;
  get_merchant: (args: {
    merchant: string;
  }) => Promise<{ result: MerchantInfo }>;
  get_merchant_count: () => Promise<{ result: number }>;
  add_merchant: (args: {
    merchant: string;
    category: CategoryTag;
  }) => Promise<{ toXDR: () => string }>;
  revoke_merchant: (args: {
    merchant: string;
  }) => Promise<{ toXDR: () => string }>;
}

let cachedReadClient: Promise<
  Client & MerchantRegistryContractMethods
> | null = null;

function getReadClient() {
  cachedReadClient ??= Client.from<MerchantRegistryContractMethods>({
    contractId: getMerchantRegistryContractId(),
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
  });
  return cachedReadClient;
}

async function getWriteClient(publicKey: string) {
  return Client.from<MerchantRegistryContractMethods>({
    contractId: getMerchantRegistryContractId(),
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey,
  });
}

/** Gọi read-only merchant_registry.list_merchants — chỉ simulate, không cần ví. */
export async function listMerchants(
  start = 0,
  limit = 50,
): Promise<MerchantInfo[]> {
  const client = await getReadClient();
  const tx = await client.list_merchants({ start, limit });
  return tx.result;
}

/** Đọc thông tin một merchant. Trả về null nếu chưa từng đăng ký (thay vì ném lỗi). */
export async function getMerchant(address: string): Promise<MerchantInfo | null> {
  const client = await getReadClient();
  try {
    const tx = await client.get_merchant({ merchant: address });
    return tx.result;
  } catch {
    return null;
  }
}

export async function getMerchantCount(): Promise<number> {
  const client = await getReadClient();
  const tx = await client.get_merchant_count();
  return tx.result;
}

// Các hàm build* dưới đây CHỈ simulate + đóng gói transaction (chưa ký) —
// admin_only, chỉ dùng ở màn hình quản trị merchant.

export async function buildAddMerchantXdr(
  admin: string,
  merchant: string,
  category: Category,
): Promise<string> {
  const client = await getWriteClient(admin);
  const tx = await client.add_merchant({
    merchant,
    category: toCategoryArg(category),
  });
  return tx.toXDR();
}

export async function buildRevokeMerchantXdr(
  admin: string,
  merchant: string,
): Promise<string> {
  const client = await getWriteClient(admin);
  const tx = await client.revoke_merchant({ merchant });
  return tx.toXDR();
}
