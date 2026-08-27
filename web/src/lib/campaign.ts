import { Client } from "@stellar/stellar-sdk/contract";

import { NETWORK_PASSPHRASE, RPC_URL } from "./config";

export type CampaignState = "Active" | "Successful" | "Failed";

export interface CampaignDetails {
  creator: string;
  token: string;
  goal: bigint;
  deadline: bigint;
  state: CampaignState;
  totalRaised: bigint;
  isClaimed: boolean;
}

interface CampaignContractMethods {
  get_creator: () => Promise<{ result: string }>;
  get_token: () => Promise<{ result: string }>;
  get_goal: () => Promise<{ result: bigint }>;
  get_deadline: () => Promise<{ result: bigint }>;
  get_state: () => Promise<{ result: unknown }>;
  get_total_raised: () => Promise<{ result: bigint }>;
  is_claimed: () => Promise<{ result: boolean }>;
  get_contribution: (args: { who: string }) => Promise<{ result: bigint }>;
  contribute: (args: {
    contributor: string;
    amount: bigint;
  }) => Promise<{ toXDR: () => string }>;
  refund: (args: {
    contributor: string;
  }) => Promise<{ toXDR: () => string }>;
  claim: () => Promise<{ toXDR: () => string }>;
}

function parseState(raw: unknown): CampaignState {
  // Enum "đơn giản" (không data) của contracts/campaign (State::Active/
  // Successful/Failed): contract.Client (dựa trên contract spec) decode
  // thành { tag: "Successful" | "Failed" | "Active" } — đã xác nhận thật
  // bằng cách gọi trực tiếp get_state() trên campaign thật ở testnet, KHÔNG
  // phải mảng [tên_variant] như suy đoán ban đầu (đã sửa sau khi phát hiện
  // qua screenshot: state hiển thị sai "Active" dù campaign đã Successful).
  const tag =
    raw && typeof raw === "object" && "tag" in raw
      ? (raw as { tag: unknown }).tag
      : raw;
  return tag === "Successful" || tag === "Failed" ? tag : "Active";
}

async function getCampaignClient(contractId: string, publicKey?: string) {
  return Client.from<CampaignContractMethods>({
    contractId,
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey,
  });
}

/** Đọc toàn bộ thông tin hiển thị của một campaign — chỉ simulate, không cần ví. */
export async function getCampaignDetails(
  contractId: string,
): Promise<CampaignDetails> {
  const client = await getCampaignClient(contractId);
  const [creator, token, goal, deadline, state, totalRaised, isClaimed] =
    await Promise.all([
      client.get_creator(),
      client.get_token(),
      client.get_goal(),
      client.get_deadline(),
      client.get_state(),
      client.get_total_raised(),
      client.is_claimed(),
    ]);
  return {
    creator: creator.result,
    token: token.result,
    goal: goal.result,
    deadline: deadline.result,
    state: parseState(state.result),
    totalRaised: totalRaised.result,
    isClaimed: isClaimed.result,
  };
}

export async function getContribution(
  contractId: string,
  who: string,
): Promise<bigint> {
  const client = await getCampaignClient(contractId);
  const tx = await client.get_contribution({ who });
  return tx.result;
}

// Các hàm build* dưới đây CHỈ simulate + đóng gói transaction (chưa ký),
// trả về XDR để giao cho hooks/useTxStatus.ts (Phần 3) ký qua ví + gửi +
// theo dõi kết quả — tách biệt "xây dựng lời gọi contract" khỏi "vòng đời
// ký/gửi/poll" để dùng lại đúng 1 chỗ cho cả 3 thao tác ghi.

export async function buildContributeXdr(
  contractId: string,
  contributor: string,
  amount: bigint,
): Promise<string> {
  const client = await getCampaignClient(contractId, contributor);
  const tx = await client.contribute({ contributor, amount });
  return tx.toXDR();
}

export async function buildRefundXdr(
  contractId: string,
  contributor: string,
): Promise<string> {
  const client = await getCampaignClient(contractId, contributor);
  const tx = await client.refund({ contributor });
  return tx.toXDR();
}

export async function buildClaimXdr(
  contractId: string,
  creator: string,
): Promise<string> {
  const client = await getCampaignClient(contractId, creator);
  const tx = await client.claim();
  return tx.toXDR();
}
