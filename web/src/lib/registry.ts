import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL, getRegistryContractId } from "./config";

// Khớp CampaignInfo trong contracts/shared/src/lib.rs. Struct #[contracttype]
// (không phải tuple-struct) decode thành object JS field-name khớp tên field Rust.
export interface CampaignInfo {
  address: string;
  creator: string;
  created_at: bigint;
}

interface RegistryContractMethods {
  list_campaigns: (args: {
    start: number;
    limit: number;
  }) => Promise<{ result: CampaignInfo[] }>;
}

let cachedClient: Promise<Client & RegistryContractMethods> | null = null;

function getRegistryClient() {
  cachedClient ??= Client.from<RegistryContractMethods>({
    contractId: getRegistryContractId(),
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
  });
  return cachedClient;
}

/** Gọi read-only registry.list_campaigns — chỉ simulate, không cần ví. */
export async function listCampaigns(
  start = 0,
  limit = 50,
): Promise<CampaignInfo[]> {
  const client = await getRegistryClient();
  const tx = await client.list_campaigns({ start, limit });
  return tx.result;
}
