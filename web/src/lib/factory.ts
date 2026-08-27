import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL, getFactoryContractId } from "./config";

interface FactoryContractMethods {
  deploy_campaign: (args: {
    creator: string;
    token: string;
    goal: bigint;
    deadline: bigint;
    salt: Buffer | Uint8Array;
  }) => Promise<{ toXDR: () => string; result: string }>;
}

async function getFactoryClient(publicKey: string) {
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
 * Build (simulate) transaction deploy_campaign — chưa ký. Vì deploy là
 * deterministic (địa chỉ = f(factory, salt)), địa chỉ campaign mới đã biết
 * ngay từ kết quả simulate, không cần chờ transaction được xác nhận mới
 * biết được.
 */
export async function buildDeployCampaignTx(
  creator: string,
  token: string,
  goal: bigint,
  deadline: bigint,
  salt: Uint8Array,
): Promise<{ xdr: string; predictedAddress: string }> {
  const client = await getFactoryClient(creator);
  const tx = await client.deploy_campaign({ creator, token, goal, deadline, salt });
  return { xdr: tx.toXDR(), predictedAddress: tx.result };
}
