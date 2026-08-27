import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL, getFactoryContractId } from "./config";

// Khớp AllocationInfo trong contracts/shared/src/lib.rs.
export interface AllocationInfo {
  address: string;
  sender: string;
  receiver: string;
  created_at: bigint;
}

interface FactoryContractMethods {
  deploy_allocation: (args: {
    sender: string;
    receiver: string;
    token: string;
    salt: Buffer | Uint8Array;
  }) => Promise<{ toXDR: () => string; result: string }>;
  list_allocations: (args: {
    start: number;
    limit: number;
  }) => Promise<{ result: AllocationInfo[] }>;
  get_allocation_count: () => Promise<{ result: number }>;
}

let cachedReadClient: Promise<Client & FactoryContractMethods> | null = null;

function getReadClient() {
  cachedReadClient ??= Client.from<FactoryContractMethods>({
    contractId: getFactoryContractId(),
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
  });
  return cachedReadClient;
}

async function getWriteClient(publicKey: string) {
  return Client.from<FactoryContractMethods>({
    contractId: getFactoryContractId(),
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey,
  });
}

/** Salt ngẫu nhiên 32 byte cho deploy xác định (deterministic deployment). */
export function generateSalt(): Uint8Array {
  return crypto.getRandomValues(new Uint8Array(32));
}

/**
 * Build (simulate) transaction deploy_allocation — chưa ký. Vì deploy là
 * deterministic (địa chỉ = f(factory, salt)), địa chỉ allocation mới đã biết
 * ngay từ kết quả simulate, không cần chờ transaction được xác nhận mới
 * biết được.
 */
export async function buildDeployAllocationTx(
  sender: string,
  receiver: string,
  token: string,
  salt: Uint8Array,
): Promise<{ xdr: string; predictedAddress: string }> {
  const client = await getWriteClient(sender);
  const tx = await client.deploy_allocation({ sender, receiver, token, salt });
  return { xdr: tx.toXDR(), predictedAddress: tx.result };
}

/** Gọi read-only factory.list_allocations — chỉ simulate, không cần ví. */
export async function listAllocations(
  start = 0,
  limit = 50,
): Promise<AllocationInfo[]> {
  const client = await getReadClient();
  const tx = await client.list_allocations({ start, limit });
  return tx.result;
}

export async function getAllocationCount(): Promise<number> {
  const client = await getReadClient();
  const tx = await client.get_allocation_count();
  return tx.result;
}
