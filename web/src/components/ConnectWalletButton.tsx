"use client";

import { useCallback, useEffect, useState } from "react";

import { mapWalletError } from "@/lib/errors";
import { shortenAddress } from "@/lib/format";
import {
  connectWallet,
  disconnectWallet,
  getConnectedAddress,
} from "@/lib/wallet";

export default function ConnectWalletButton() {
  const [address, setAddress] = useState<string | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getConnectedAddress()
      .then(setAddress)
      .catch(() => setAddress(null));
  }, []);

  const handleConnect = useCallback(async () => {
    setConnecting(true);
    setError(null);
    try {
      const addr = await connectWallet();
      setAddress(addr);
    } catch (err) {
      setError(mapWalletError(err));
    } finally {
      setConnecting(false);
    }
  }, []);

  const handleDisconnect = useCallback(async () => {
    await disconnectWallet();
    setAddress(null);
  }, []);

  if (address) {
    return (
      <button
        type="button"
        onClick={handleDisconnect}
        className="min-h-11 min-w-11 rounded-full border border-border-strong px-4 font-mono text-sm text-foreground transition-colors hover:bg-surface-hover"
      >
        {shortenAddress(address)}
      </button>
    );
  }

  return (
    <div className="flex flex-col items-end gap-1">
      <button
        type="button"
        onClick={handleConnect}
        disabled={connecting}
        className="min-h-11 min-w-11 rounded-full bg-accent px-4 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
      >
        {connecting ? "Đang kết nối…" : "Kết nối ví"}
      </button>
      {error && (
        <p className="max-w-[220px] text-right text-xs text-danger">{error}</p>
      )}
    </div>
  );
}
