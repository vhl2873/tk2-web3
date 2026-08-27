"use client";

import Link from "next/link";
import { useEffect, useState, type FormEvent } from "react";

import TxStatusView from "@/components/TxStatusView";
import { useTxStatus } from "@/hooks/useTxStatus";
import { mapError } from "@/lib/errors";
import { buildDeployCampaignTx, generateSalt } from "@/lib/factory";
import { getConnectedAddress } from "@/lib/wallet";

// Định dạng contract id Stellar/Soroban: bắt đầu bằng "C", 56 ký tự base32.
const CONTRACT_ID_PATTERN = /^C[A-Z2-7]{55}$/;

export default function NewCampaignPage() {
  const [connectedAddress, setConnectedAddress] = useState<string | null>(
    null,
  );
  const [token, setToken] = useState("");
  const [goal, setGoal] = useState("");
  const [deadline, setDeadline] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [createdAddress, setCreatedAddress] = useState<string | null>(null);

  const deployStatus = useTxStatus("factory");

  useEffect(() => {
    getConnectedAddress()
      .then(setConnectedAddress)
      .catch(() => setConnectedAddress(null));
  }, []);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setFormError(null);
    setCreatedAddress(null);

    if (!connectedAddress) {
      setFormError("Kết nối ví trước khi tạo campaign.");
      return;
    }
    if (!CONTRACT_ID_PATTERN.test(token)) {
      setFormError("Địa chỉ token không hợp lệ (phải dạng C... 56 ký tự).");
      return;
    }
    if (!/^\d+$/.test(goal) || BigInt(goal) <= 0n) {
      setFormError("Mục tiêu (goal) phải là số nguyên dương.");
      return;
    }
    const deadlineMs = new Date(deadline).getTime();
    const nowSeconds = BigInt(Math.floor(Date.now() / 1000));
    const deadlineSeconds = BigInt(Math.floor(deadlineMs / 1000));
    if (!deadline || Number.isNaN(deadlineMs) || deadlineSeconds <= nowSeconds) {
      setFormError("Hạn chót phải là một thời điểm trong tương lai.");
      return;
    }

    try {
      const salt = generateSalt();
      const { xdr, predictedAddress } = await buildDeployCampaignTx(
        connectedAddress,
        token,
        BigInt(goal),
        deadlineSeconds,
        salt,
      );
      setCreatedAddress(predictedAddress);
      await deployStatus.submit(xdr, connectedAddress);
    } catch (err) {
      setFormError(mapError(err, "factory"));
    }
  }

  const busy =
    deployStatus.state === "signing" || deployStatus.state === "pending";

  return (
    <div className="mx-auto flex w-full max-w-md flex-1 flex-col gap-6 px-4 py-8">
      <div>
        <span className="font-mono text-xs tracking-[0.2em] text-accent uppercase">
          Chiến dịch mới
        </span>
        <h1 className="mt-1 font-display text-2xl font-medium tracking-tight">
          Đặt mục tiêu, ấn định hạn chót
        </h1>
      </div>

      {!connectedAddress && (
        <p className="rounded-lg border border-border bg-surface px-4 py-3 text-sm text-muted">
          Kết nối ví ở góc trên trước khi tạo campaign.
        </p>
      )}

      <form onSubmit={handleSubmit} className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <label htmlFor="token" className="text-sm font-medium">
            Địa chỉ token (SEP-41)
          </label>
          <input
            id="token"
            value={token}
            onChange={(e) => setToken(e.target.value)}
            placeholder="C..."
            className="min-h-11 rounded-lg border border-border-strong bg-surface px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
          />
        </div>

        <div className="flex flex-col gap-1">
          <label htmlFor="goal" className="text-sm font-medium">
            Mục tiêu (đơn vị nhỏ nhất của token)
          </label>
          <input
            id="goal"
            type="number"
            min="1"
            step="1"
            inputMode="numeric"
            value={goal}
            onChange={(e) => setGoal(e.target.value)}
            className="tabular min-h-11 rounded-lg border border-border-strong bg-surface px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
          />
        </div>

        <div className="flex flex-col gap-1">
          <label htmlFor="deadline" className="text-sm font-medium">
            Hạn chót
          </label>
          <input
            id="deadline"
            type="datetime-local"
            value={deadline}
            onChange={(e) => setDeadline(e.target.value)}
            className="min-h-11 rounded-lg border border-border-strong bg-surface px-3 text-base text-foreground focus:border-accent focus:outline-none"
          />
        </div>

        {formError && <p className="text-sm text-danger">{formError}</p>}

        <button
          type="submit"
          disabled={busy}
          className="min-h-11 rounded-full bg-accent px-5 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
        >
          {deployStatus.state === "signing"
            ? "Đang chờ ký…"
            : deployStatus.state === "pending"
              ? "Đang tạo…"
              : "Tạo campaign"}
        </button>

        <TxStatusView status={deployStatus} />

        {deployStatus.state === "success" && createdAddress && (
          <Link
            href={`/campaign/${createdAddress}`}
            className="text-sm font-medium text-accent underline underline-offset-2"
          >
            Xem campaign vừa tạo →
          </Link>
        )}
      </form>
    </div>
  );
}
