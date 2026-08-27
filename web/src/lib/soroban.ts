import { rpc } from "@stellar/stellar-sdk";

import { RPC_URL } from "./config";

// Client RPC dùng chung để simulate/submit transaction và poll
// getTransaction/getEvents (dùng ở hooks/useTxStatus.ts, hooks/useContractEvents.ts
// và các trang gọi contract ở phần sau).
export const server = new rpc.Server(RPC_URL);

export function explorerTxUrl(hash: string): string {
  return `https://stellar.expert/explorer/testnet/tx/${hash}`;
}

export function explorerContractUrl(contractId: string): string {
  return `https://stellar.expert/explorer/testnet/contract/${contractId}`;
}
