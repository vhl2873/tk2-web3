import { Networks, StellarWalletsKit } from "@creit.tech/stellar-wallets-kit";
import { AlbedoModule } from "@creit.tech/stellar-wallets-kit/modules/albedo";
import { FreighterModule } from "@creit.tech/stellar-wallets-kit/modules/freighter";
import { LobstrModule } from "@creit.tech/stellar-wallets-kit/modules/lobstr";
import { xBullModule } from "@creit.tech/stellar-wallets-kit/modules/xbull";

import { NETWORK_PASSPHRASE } from "./config";

// StellarWalletsKit dùng API static (không phải `new StellarWalletsKit()`).
// init() chỉ chạy client-side (đụng tới window/DOM), nên các hàm ở đây chỉ
// được gọi từ Client Component — không import module này vào Server Component.
let initialized = false;

function ensureInit(): void {
  if (initialized) return;
  initialized = true;
  StellarWalletsKit.init({
    modules: [
      new FreighterModule(),
      new xBullModule(),
      new LobstrModule(),
      new AlbedoModule(),
    ],
    network: NETWORK_PASSPHRASE as Networks,
  });
}

/** Mở modal chọn ví (Freighter/xBull/Lobstr/Albedo), kết nối, trả về địa chỉ. */
export async function connectWallet(): Promise<string> {
  ensureInit();
  const { address } = await StellarWalletsKit.authModal();
  return address;
}

/** Địa chỉ đang kết nối trong bộ nhớ của kit, hoặc null nếu chưa kết nối. */
export async function getConnectedAddress(): Promise<string | null> {
  ensureInit();
  try {
    const { address } = await StellarWalletsKit.getAddress();
    return address || null;
  } catch {
    return null;
  }
}

export async function signTransactionXdr(
  xdr: string,
  address: string,
): Promise<string> {
  ensureInit();
  const { signedTxXdr } = await StellarWalletsKit.signTransaction(xdr, {
    address,
    networkPassphrase: NETWORK_PASSPHRASE,
  });
  return signedTxXdr;
}

export async function disconnectWallet(): Promise<void> {
  await StellarWalletsKit.disconnect();
}
