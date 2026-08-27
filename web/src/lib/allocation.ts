import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL } from "./config";
import type { Category, CategoryTag } from "./merchantRegistry";
import { toCategoryArg } from "./merchantRegistry";

// Khớp Envelope trong contracts/shared/src/lib.rs.
export interface Envelope {
  category: CategoryTag;
  balance: bigint;
  expires_at: bigint;
}

export interface AllocationDetails {
  sender: string;
  receiver: string;
  registry: string;
  token: string;
  isFunded: boolean;
  isRefunded: boolean;
  freeCash: bigint;
  fundedAt: bigint;
  envelopes: Envelope[];
}

export interface EnvelopeInput {
  category: Category;
  amount: bigint;
  expiresAt: bigint;
}

interface AllocationContractMethods {
  get_sender: () => Promise<{ result: string }>;
  get_receiver: () => Promise<{ result: string }>;
  get_registry: () => Promise<{ result: string }>;
  get_token: () => Promise<{ result: string }>;
  is_funded: () => Promise<{ result: boolean }>;
  is_refunded: () => Promise<{ result: boolean }>;
  get_free_cash: () => Promise<{ result: bigint }>;
  get_funded_at: () => Promise<{ result: bigint }>;
  get_envelopes: () => Promise<{ result: Envelope[] }>;
  fund: (args: {
    envelopes: Array<[CategoryTag, bigint, bigint]>;
    free_cash: bigint;
  }) => Promise<{ toXDR: () => string }>;
  redeem: (args: {
    merchant: string;
    envelope_id: number;
    amount: bigint;
  }) => Promise<{ toXDR: () => string }>;
  withdraw_free: (args: {
    amount: bigint;
  }) => Promise<{ toXDR: () => string }>;
  sweep_expired: () => Promise<{ toXDR: () => string }>;
  refund: () => Promise<{ toXDR: () => string }>;
}

async function getAllocationClient(contractId: string, publicKey?: string) {
  return Client.from<AllocationContractMethods>({
    contractId,
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey,
  });
}

/** Đọc toàn bộ thông tin hiển thị của một allocation — chỉ simulate, không cần ví. */
export async function getAllocationDetails(
  contractId: string,
): Promise<AllocationDetails> {
  const client = await getAllocationClient(contractId);
  const [
    sender,
    receiver,
    registry,
    token,
    isFunded,
    isRefunded,
    freeCash,
    fundedAt,
    envelopes,
  ] = await Promise.all([
    client.get_sender(),
    client.get_receiver(),
    client.get_registry(),
    client.get_token(),
    client.is_funded(),
    client.is_refunded(),
    client.get_free_cash(),
    client.get_funded_at(),
    client.get_envelopes(),
  ]);
  return {
    sender: sender.result,
    receiver: receiver.result,
    registry: registry.result,
    token: token.result,
    isFunded: isFunded.result,
    isRefunded: isRefunded.result,
    freeCash: freeCash.result,
    fundedAt: fundedAt.result,
    envelopes: envelopes.result,
  };
}

// Các hàm build* dưới đây CHỈ simulate + đóng gói transaction (chưa ký),
// trả về XDR để giao cho hooks/useTxStatus.ts ký qua ví + gửi + theo dõi
// kết quả — cùng quy ước đã dùng cho campaign trước đây.

/**
 * `envelopes` được truyền dạng object dễ đọc ({category, amount, expiresAt})
 * ở tầng gọi, rồi đóng gói lại thành đúng tuple (Category, i128, u64) mà
 * contract mong đợi ngay tại đây — người gọi không cần biết chi tiết mã hoá
 * tuple/enum của Soroban.
 */
export async function buildFundXdr(
  contractId: string,
  sender: string,
  envelopes: EnvelopeInput[],
  freeCash: bigint,
): Promise<string> {
  const client = await getAllocationClient(contractId, sender);
  const tx = await client.fund({
    envelopes: envelopes.map(
      (e) => [toCategoryArg(e.category), e.amount, e.expiresAt] as [
        CategoryTag,
        bigint,
        bigint,
      ],
    ),
    free_cash: freeCash,
  });
  return tx.toXDR();
}

export async function buildRedeemXdr(
  contractId: string,
  receiver: string,
  merchant: string,
  envelopeId: number,
  amount: bigint,
): Promise<string> {
  const client = await getAllocationClient(contractId, receiver);
  const tx = await client.redeem({
    merchant,
    envelope_id: envelopeId,
    amount,
  });
  return tx.toXDR();
}

export async function buildWithdrawFreeXdr(
  contractId: string,
  receiver: string,
  amount: bigint,
): Promise<string> {
  const client = await getAllocationClient(contractId, receiver);
  const tx = await client.withdraw_free({ amount });
  return tx.toXDR();
}

/** Permissionless trên contract — nhưng vẫn cần một ví đã kết nối để ký/trả phí mạng. */
export async function buildSweepExpiredXdr(
  contractId: string,
  caller: string,
): Promise<string> {
  const client = await getAllocationClient(contractId, caller);
  const tx = await client.sweep_expired();
  return tx.toXDR();
}

export async function buildRefundXdr(
  contractId: string,
  sender: string,
): Promise<string> {
  const client = await getAllocationClient(contractId, sender);
  const tx = await client.refund();
  return tx.toXDR();
}
