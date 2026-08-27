"use client";

import { useEffect, useMemo, useState } from "react";

import { useContractEvents } from "@/hooks/useContractEvents";
import { useTxStatus } from "@/hooks/useTxStatus";
import {
  buildClaimXdr,
  buildContributeXdr,
  buildRefundXdr,
  type CampaignDetails,
  getContribution,
} from "@/lib/campaign";
import { mapError } from "@/lib/errors";
import { formatDate, shortenAddress } from "@/lib/format";
import { getConnectedAddress } from "@/lib/wallet";

import TxStatusView from "./TxStatusView";

function decodeEventAmount(data: unknown): bigint {
  if (typeof data === "bigint") return data;
  if (data && typeof data === "object" && "amount" in data) {
    const amount = (data as { amount?: unknown }).amount;
    if (typeof amount === "bigint") return amount;
  }
  return 0n;
}

function stateLabel(state: CampaignDetails["state"]): string {
  switch (state) {
    case "Active":
      return "Đang gây quỹ";
    case "Successful":
      return "Thành công";
    case "Failed":
      return "Thất bại";
  }
}

function stateColorClass(state: CampaignDetails["state"]): string {
  switch (state) {
    case "Active":
      return "bg-accent";
    case "Successful":
      return "bg-success";
    case "Failed":
      return "bg-danger";
  }
}

export default function CampaignDetail({
  address,
  initialDetails,
  startLedger,
}: {
  address: string;
  initialDetails: CampaignDetails;
  startLedger: number;
}) {
  const [connectedAddress, setConnectedAddress] = useState<string | null>(
    null,
  );
  const [myContribution, setMyContribution] = useState<bigint | null>(null);
  const [amountInput, setAmountInput] = useState("");
  const [amountError, setAmountError] = useState<string | null>(null);

  const { events, error: eventsError } = useContractEvents({
    contractId: address,
    startLedger,
  });

  // Tổng raised hiển thị = giá trị lúc tải trang + phần tăng/giảm từ các
  // event contrib/refund mới nhận được từ đó — đây là chỗ thanh tiến độ
  // "tự cập nhật" theo đúng yêu cầu, dựa trên hooks/useContractEvents.ts.
  const liveTotalRaised = useMemo(() => {
    let total = initialDetails.totalRaised;
    for (const event of events) {
      const kind = event.topic[0];
      const amount = decodeEventAmount(event.data);
      if (kind === "contrib") total += amount;
      else if (kind === "refund") total -= amount;
    }
    return total;
  }, [events, initialDetails.totalRaised]);

  const progressPercent =
    initialDetails.goal > 0n
      ? Math.min(100, Number((liveTotalRaised * 100n) / initialDetails.goal))
      : 0;

  useEffect(() => {
    getConnectedAddress()
      .then(setConnectedAddress)
      .catch(() => setConnectedAddress(null));
  }, []);

  // Reset myContribution NGAY TRONG LÚC RENDER khi connectedAddress đổi
  // (kể cả về null lúc ngắt ví) — không setState ở đầu effect, tránh
  // react-hooks/set-state-in-effect (cùng pattern đã dùng ở useContractEvents).
  const [trackedAddress, setTrackedAddress] = useState(connectedAddress);
  if (trackedAddress !== connectedAddress) {
    setTrackedAddress(connectedAddress);
    setMyContribution(null);
  }

  useEffect(() => {
    if (!connectedAddress) return;
    let cancelled = false;
    getContribution(address, connectedAddress)
      .then((c) => {
        if (!cancelled) setMyContribution(c);
      })
      .catch(() => {
        if (!cancelled) setMyContribution(null);
      });
    return () => {
      cancelled = true;
    };
  }, [address, connectedAddress]);

  const contributeStatus = useTxStatus("campaign");
  const refundStatus = useTxStatus("campaign");
  const claimStatus = useTxStatus("campaign");

  const busy = (s: { state: string }) =>
    s.state === "signing" || s.state === "pending";

  async function handleContribute() {
    if (!connectedAddress) return;
    if (!/^\d+$/.test(amountInput)) {
      setAmountError("Nhập một số nguyên dương.");
      return;
    }
    const amount = BigInt(amountInput);
    if (amount <= 0n) {
      setAmountError("Số lượng phải lớn hơn 0.");
      return;
    }
    setAmountError(null);
    try {
      const xdr = await buildContributeXdr(address, connectedAddress, amount);
      await contributeStatus.submit(xdr, connectedAddress);
      setAmountInput("");
    } catch (err) {
      setAmountError(mapError(err, "campaign"));
    }
  }

  async function handleRefund() {
    if (!connectedAddress) return;
    try {
      const xdr = await buildRefundXdr(address, connectedAddress);
      await refundStatus.submit(xdr, connectedAddress);
    } catch (err) {
      console.error(mapError(err, "campaign"));
    }
  }

  async function handleClaim() {
    if (!connectedAddress) return;
    try {
      const xdr = await buildClaimXdr(address, connectedAddress);
      await claimStatus.submit(xdr, connectedAddress);
    } catch (err) {
      console.error(mapError(err, "campaign"));
    }
  }

  const isCreator = connectedAddress === initialDetails.creator;

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-1 flex-col gap-6 px-4 py-6">
      <div>
        <h1 className="tabular font-mono text-lg break-all text-foreground">
          {shortenAddress(address, 6)}
        </h1>
        <p className="mt-1 text-sm text-muted">
          Người tạo: {shortenAddress(initialDetails.creator)} · Hạn:{" "}
          <span className="tabular">{formatDate(initialDetails.deadline)}</span>
        </p>
      </div>

      <div className="flex flex-col gap-3 rounded-xl border border-border bg-surface p-5">
        {/* Thanh tiến độ dạng "quỹ đạo" — vệt sáng chạy theo % đạt được,
            điểm đánh dấu là một ngôi sao, khớp motif ✦ dùng xuyên suốt giao diện. */}
        <div className="relative mt-2 h-1.5 w-full rounded-full bg-white/10">
          <div
            className="h-full rounded-full bg-gradient-to-r from-accent/50 to-accent transition-all duration-500"
            style={{ width: `${progressPercent}%` }}
          />
          <div
            className="absolute top-1/2 h-3 w-3 -translate-y-1/2 rounded-full bg-accent shadow-[0_0_10px_2px_rgba(232,176,75,0.55)] transition-all duration-500"
            style={{ left: `calc(${progressPercent}% - 6px)` }}
          />
        </div>
        <div className="flex items-center justify-between">
          <p className="tabular font-mono text-sm text-foreground">
            {liveTotalRaised.toString()} / {initialDetails.goal.toString()}{" "}
            <span className="text-muted">({progressPercent}%)</span>
          </p>
          <span className="flex items-center gap-1.5 text-xs text-muted">
            <span
              className={`h-1.5 w-1.5 rounded-full ${stateColorClass(initialDetails.state)}`}
            />
            {stateLabel(initialDetails.state)}
          </span>
        </div>
        {eventsError && (
          <p className="text-xs text-danger">
            Không cập nhật được sự kiện mới: {eventsError}
          </p>
        )}
      </div>

      {connectedAddress && myContribution !== null && myContribution > 0n && (
        <p className="tabular text-sm text-muted">
          Bạn đã đóng góp: {myContribution.toString()}
        </p>
      )}

      {!connectedAddress && (
        <p className="rounded-lg border border-border bg-surface px-4 py-3 text-sm text-muted">
          Kết nối ví ở góc trên để đóng góp hoặc rút quỹ.
        </p>
      )}

      {connectedAddress && initialDetails.state === "Active" && (
        <div className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-4">
          <label htmlFor="amount" className="text-sm font-medium">
            Số lượng đóng góp (đơn vị nhỏ nhất của token)
          </label>
          <input
            id="amount"
            type="number"
            min="1"
            step="1"
            inputMode="numeric"
            value={amountInput}
            onChange={(e) => setAmountInput(e.target.value)}
            className="tabular min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
          />
          {amountError && <p className="text-xs text-danger">{amountError}</p>}
          <button
            type="button"
            onClick={handleContribute}
            disabled={busy(contributeStatus)}
            className="min-h-11 rounded-full bg-accent px-5 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
          >
            {contributeStatus.state === "signing"
              ? "Đang chờ ký…"
              : contributeStatus.state === "pending"
                ? "Đang xử lý…"
                : "Đóng góp"}
          </button>
          <TxStatusView status={contributeStatus} />
        </div>
      )}

      {connectedAddress &&
        initialDetails.state === "Failed" &&
        myContribution !== null &&
        myContribution > 0n && (
          <div className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-4">
            <button
              type="button"
              onClick={handleRefund}
              disabled={busy(refundStatus)}
              className="min-h-11 rounded-full bg-accent px-5 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
            >
              {busy(refundStatus) ? "Đang xử lý…" : "Hoàn tiền"}
            </button>
            <TxStatusView status={refundStatus} />
          </div>
        )}

      {connectedAddress &&
        initialDetails.state === "Successful" &&
        isCreator &&
        !initialDetails.isClaimed && (
          <div className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-4">
            <button
              type="button"
              onClick={handleClaim}
              disabled={busy(claimStatus)}
              className="min-h-11 rounded-full bg-accent px-5 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
            >
              {busy(claimStatus) ? "Đang xử lý…" : "Rút quỹ"}
            </button>
            <TxStatusView status={claimStatus} />
          </div>
        )}
    </div>
  );
}
