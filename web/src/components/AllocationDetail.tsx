"use client";

import { GraduationCap, Pill, RefreshCw, Stethoscope } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { useContractEvents } from "@/hooks/useContractEvents";
import { useTxStatus } from "@/hooks/useTxStatus";
import {
  buildFundXdr,
  buildRedeemXdr,
  buildRefundXdr,
  buildSweepExpiredXdr,
  buildWithdrawFreeXdr,
  getAllocationDetails,
  type AllocationDetails,
  type Envelope,
} from "@/lib/allocation";
import { mapError } from "@/lib/errors";
import { formatDate, shortenAddress } from "@/lib/format";
import type { Category } from "@/lib/merchantRegistry";
import { getConnectedAddress } from "@/lib/wallet";

import TxStatusView from "./TxStatusView";

const REFUND_WINDOW_SECS = 24 * 60 * 60;
const MAX_BOUND_PERCENT = 70n;

const CATEGORY_META: Record<Category, { label: string; Icon: typeof Pill }> = {
  School: { label: "Học phí", Icon: GraduationCap },
  Pharmacy: { label: "Nhà thuốc", Icon: Pill },
  Clinic: { label: "Phòng khám", Icon: Stethoscope },
};

interface EnvelopeRow {
  category: Category;
  amount: string;
  expiresAt: string; // datetime-local input value
}

interface ActivityEntry {
  id: string;
  message: string;
  at: number;
}

function isEnvelopeExpired(envelope: Envelope, nowSecs: number): boolean {
  return nowSecs >= Number(envelope.expires_at);
}

function toUnixSeconds(datetimeLocal: string): bigint | null {
  const ms = new Date(datetimeLocal).getTime();
  if (!datetimeLocal || Number.isNaN(ms)) return null;
  return BigInt(Math.floor(ms / 1000));
}

export default function AllocationDetail({
  address,
  initialDetails,
  startLedger,
}: {
  address: string;
  initialDetails: AllocationDetails;
  startLedger: number;
}) {
  const [connectedAddress, setConnectedAddress] = useState<string | null>(
    null,
  );
  const [details, setDetails] = useState(initialDetails);
  const [activity, setActivity] = useState<ActivityEntry[]>([]);
  const [detailsError, setDetailsError] = useState<string | null>(null);

  const { events, error: eventsError } = useContractEvents({
    contractId: address,
    startLedger,
  });
  const processedCountRef = useRef(0);

  // `Date.now()` không được gọi trực tiếp lúc render (impure — React purity
  // rule). Đưa "thời điểm hiện tại" vào state, cập nhật qua effect, chỉ dùng
  // để hiển thị (hạn phong bì/cửa sổ hoàn tiền) — không quyết định đúng/sai
  // ở tầng hợp đồng, chỉ ảnh hưởng những gì UI cho phép bấm.
  const [nowSecs, setNowSecs] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    const interval = setInterval(() => {
      setNowSecs(Math.floor(Date.now() / 1000));
    }, 30_000);
    return () => clearInterval(interval);
  }, []);

  useEffect(() => {
    getConnectedAddress()
      .then(setConnectedAddress)
      .catch(() => setConnectedAddress(null));
  }, []);

  async function refetch() {
    try {
      const fresh = await getAllocationDetails(address);
      setDetails(fresh);
      setDetailsError(null);
    } catch (err) {
      setDetailsError(
        err instanceof Error ? err.message : "Không tải lại được dữ liệu.",
      );
    }
  }

  // Xử lý CHỈ những event mới kể từ lần render trước — events là mảng tích
  // luỹ dần từ useContractEvents, không phải danh sách "mới nhất mỗi lần".
  useEffect(() => {
    const newEvents = events.slice(processedCountRef.current);
    if (newEvents.length === 0) return;
    processedCountRef.current = events.length;

    const newActivity: ActivityEntry[] = [];
    let needsRefetch = false;

    for (const event of newEvents) {
      const kind = event.topic[0];
      if (kind === "redeem") {
        const merchant = event.topic[2];
        const [, amount, remaining] = event.data as [number, bigint, bigint];
        setDetails((prev) => {
          const nextEnvelopes = prev.envelopes.slice();
          const id = (event.data as [number, bigint, bigint])[0];
          const current = nextEnvelopes[id];
          if (current) {
            nextEnvelopes[id] = { ...current, balance: remaining };
          }
          return { ...prev, envelopes: nextEnvelopes };
        });
        newActivity.push({
          id: event.id,
          message: `Đã chi ${amount.toString()} tại merchant ${shortenAddress(
            String(merchant),
          )}`,
          at: Date.now(),
        });
      } else if (kind === "withdraw") {
        const [, remaining] = event.data as [bigint, bigint];
        setDetails((prev) => ({ ...prev, freeCash: remaining }));
        newActivity.push({
          id: event.id,
          message: "Người nhận vừa rút tiền tự do.",
          at: Date.now(),
        });
      } else if (kind === "fund" || kind === "sweep" || kind === "refund") {
        needsRefetch = true;
        if (kind === "sweep") {
          newActivity.push({
            id: event.id,
            message: "Đã quét phong bì hết hạn thành tiền tự do.",
            at: Date.now(),
          });
        } else if (kind === "refund") {
          newActivity.push({
            id: event.id,
            message: "Khoản gửi đã được hoàn tiền cho người gửi.",
            at: Date.now(),
          });
        }
      }
    }

    if (newActivity.length > 0) {
      setActivity((prev) => [...newActivity, ...prev].slice(0, 20));
    }
    if (needsRefetch) {
      refetch();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [events]);

  const isSender = connectedAddress === details.sender;
  const isReceiver = connectedAddress === details.receiver;

  const fundStatus = useTxStatus("allocation");
  const redeemStatus = useTxStatus("allocation");
  const withdrawStatus = useTxStatus("allocation");
  const sweepStatus = useTxStatus("allocation");
  const refundStatus = useTxStatus("allocation");

  const busy = (s: { state: string }) =>
    s.state === "signing" || s.state === "pending";

  // --- Fund form (người gửi, trước khi funded) ---
  const [rows, setRows] = useState<EnvelopeRow[]>([
    { category: "School", amount: "", expiresAt: "" },
  ]);
  const [freeCashInput, setFreeCashInput] = useState("");
  const [fundError, setFundError] = useState<string | null>(null);

  function addRow() {
    setRows((prev) => [
      ...prev,
      { category: "School", amount: "", expiresAt: "" },
    ]);
  }

  function removeRow(index: number) {
    setRows((prev) => prev.filter((_, i) => i !== index));
  }

  function updateRow(index: number, patch: Partial<EnvelopeRow>) {
    setRows((prev) =>
      prev.map((row, i) => (i === index ? { ...row, ...patch } : row)),
    );
  }

  async function handleFund() {
    if (!connectedAddress) return;
    setFundError(null);

    const freeCash = /^\d+$/.test(freeCashInput) ? BigInt(freeCashInput) : 0n;
    const parsedRows: { category: Category; amount: bigint; expiresAt: bigint }[] =
      [];
    for (const row of rows) {
      if (!row.amount && !row.expiresAt) continue; // dòng bỏ trống, bỏ qua
      if (!/^\d+$/.test(row.amount) || BigInt(row.amount) <= 0n) {
        setFundError("Mỗi phong bì cần số tiền là số nguyên dương.");
        return;
      }
      const expiresAt = toUnixSeconds(row.expiresAt);
      if (expiresAt === null) {
        setFundError("Mỗi phong bì cần một hạn dùng trong tương lai.");
        return;
      }
      parsedRows.push({
        category: row.category,
        amount: BigInt(row.amount),
        expiresAt,
      });
    }

    const envelopeTotal = parsedRows.reduce((sum, r) => sum + r.amount, 0n);
    const total = envelopeTotal + freeCash;
    if (total <= 0n) {
      setFundError("Tổng khoản gửi phải lớn hơn 0.");
      return;
    }
    if (envelopeTotal * 100n > total * MAX_BOUND_PERCENT) {
      setFundError(
        "Tổng các phong bì vượt quá 70% khoản gửi — phần còn lại phải là tiền tự do.",
      );
      return;
    }

    try {
      const xdr = await buildFundXdr(
        address,
        connectedAddress,
        parsedRows.map((r) => ({
          category: r.category,
          amount: r.amount,
          expiresAt: r.expiresAt,
        })),
        freeCash,
      );
      await fundStatus.submit(xdr, connectedAddress);
      await refetch();
    } catch (err) {
      setFundError(mapError(err, "allocation"));
    }
  }

  // --- Redeem (người nhận, chi tại merchant) ---
  const [redeemInputs, setRedeemInputs] = useState<
    Record<number, { merchant: string; amount: string }>
  >({});
  const [redeemError, setRedeemError] = useState<string | null>(null);

  async function handleRedeem(envelopeId: number) {
    if (!connectedAddress) return;
    setRedeemError(null);
    const input = redeemInputs[envelopeId];
    if (!input?.merchant || !/^\d+$/.test(input.amount ?? "")) {
      setRedeemError("Nhập địa chỉ merchant và số tiền hợp lệ.");
      return;
    }
    try {
      const xdr = await buildRedeemXdr(
        address,
        connectedAddress,
        input.merchant,
        envelopeId,
        BigInt(input.amount),
      );
      await redeemStatus.submit(xdr, connectedAddress);
    } catch (err) {
      setRedeemError(mapError(err, "allocation"));
    }
  }

  // --- Withdraw free cash (người nhận) ---
  const [withdrawAmount, setWithdrawAmount] = useState("");
  const [withdrawError, setWithdrawError] = useState<string | null>(null);

  async function handleWithdraw() {
    if (!connectedAddress) return;
    if (!/^\d+$/.test(withdrawAmount)) {
      setWithdrawError("Nhập một số nguyên dương.");
      return;
    }
    setWithdrawError(null);
    try {
      const xdr = await buildWithdrawFreeXdr(
        address,
        connectedAddress,
        BigInt(withdrawAmount),
      );
      await withdrawStatus.submit(xdr, connectedAddress);
      setWithdrawAmount("");
    } catch (err) {
      setWithdrawError(mapError(err, "allocation"));
    }
  }

  // --- Sweep expired (permissionless) ---
  async function handleSweep() {
    if (!connectedAddress) return;
    try {
      const xdr = await buildSweepExpiredXdr(address, connectedAddress);
      await sweepStatus.submit(xdr, connectedAddress);
    } catch (err) {
      console.error(mapError(err, "allocation"));
    }
  }

  // --- Refund (người gửi, trong 24h) ---
  const refundDeadline = Number(details.fundedAt) + REFUND_WINDOW_SECS;
  const withinRefundWindow = nowSecs <= refundDeadline;

  async function handleRefund() {
    if (!connectedAddress) return;
    try {
      const xdr = await buildRefundXdr(address, connectedAddress);
      await refundStatus.submit(xdr, connectedAddress);
      await refetch();
    } catch (err) {
      console.error(mapError(err, "allocation"));
    }
  }

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-1 flex-col gap-6 px-4 py-6">
      <div>
        <h1 className="tabular font-mono text-lg break-all text-foreground">
          {shortenAddress(address, 6)}
        </h1>
        <p className="mt-1 text-sm text-muted">
          Người gửi: {shortenAddress(details.sender)} · Người nhận:{" "}
          {shortenAddress(details.receiver)}
        </p>
      </div>

      {details.isRefunded && (
        <p className="rounded-lg border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
          Khoản gửi này đã được hoàn tiền cho người gửi — không còn thao tác
          nào khác.
        </p>
      )}

      {!connectedAddress && (
        <p className="rounded-lg border border-border bg-surface px-4 py-3 text-sm text-muted">
          Kết nối ví ở góc trên để thao tác với khoản gửi này.
        </p>
      )}

      {detailsError && (
        <p className="rounded-lg border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
          Không tải lại được dữ liệu mới nhất: {detailsError}
        </p>
      )}

      {/* Nạp tiền — chỉ người gửi, chỉ khi chưa funded */}
      {!details.isFunded && isSender && (
        <div className="flex flex-col gap-4 rounded-xl border border-border bg-surface p-4">
          <h2 className="font-display text-base font-medium">
            Nạp tiền vào khoản gửi
          </h2>
          {rows.map((row, index) => {
            const Icon = CATEGORY_META[row.category].Icon;
            return (
              <div
                key={index}
                className="flex flex-col gap-2 rounded-lg border border-border-strong p-3"
              >
                <div className="flex items-center gap-2">
                  <Icon className="h-4 w-4 text-accent" aria-hidden="true" />
                  <select
                    value={row.category}
                    onChange={(e) =>
                      updateRow(index, {
                        category: e.target.value as Category,
                      })
                    }
                    className="min-h-11 flex-1 rounded-lg border border-border-strong bg-background px-3 text-base text-foreground focus:border-accent focus:outline-none"
                  >
                    {(Object.keys(CATEGORY_META) as Category[]).map((c) => (
                      <option key={c} value={c}>
                        {CATEGORY_META[c].label}
                      </option>
                    ))}
                  </select>
                  {rows.length > 1 && (
                    <button
                      type="button"
                      onClick={() => removeRow(index)}
                      className="min-h-11 min-w-11 rounded-full border border-border-strong px-3 text-sm text-muted hover:bg-surface-hover"
                    >
                      Xoá
                    </button>
                  )}
                </div>
                <input
                  type="number"
                  inputMode="numeric"
                  placeholder="Số tiền cho phong bì"
                  value={row.amount}
                  onChange={(e) => updateRow(index, { amount: e.target.value })}
                  className="tabular min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
                />
                <input
                  type="datetime-local"
                  value={row.expiresAt}
                  onChange={(e) =>
                    updateRow(index, { expiresAt: e.target.value })
                  }
                  className="min-h-11 rounded-lg border border-border-strong bg-background px-3 text-base text-foreground focus:border-accent focus:outline-none"
                />
              </div>
            );
          })}
          <button
            type="button"
            onClick={addRow}
            className="min-h-11 rounded-full border border-border-strong px-4 text-sm text-foreground hover:bg-surface-hover"
          >
            + Thêm phong bì
          </button>

          <div className="flex flex-col gap-1">
            <label htmlFor="free-cash" className="text-sm font-medium">
              Tiền tự do (người nhận toàn quyền sử dụng)
            </label>
            <input
              id="free-cash"
              type="number"
              inputMode="numeric"
              value={freeCashInput}
              onChange={(e) => setFreeCashInput(e.target.value)}
              className="tabular min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
            />
          </div>

          {fundError && <p className="text-xs text-danger">{fundError}</p>}
          <button
            type="button"
            onClick={handleFund}
            disabled={busy(fundStatus) || !connectedAddress}
            className="min-h-11 rounded-full bg-accent px-5 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
          >
            {fundStatus.state === "signing"
              ? "Đang chờ ký…"
              : fundStatus.state === "pending"
                ? "Đang xử lý…"
                : "Nạp tiền"}
          </button>
          <TxStatusView status={fundStatus} />
        </div>
      )}

      {/* Danh sách phong bì — sau khi funded */}
      {details.isFunded && (
        <div className="flex flex-col gap-3 rounded-xl border border-border bg-surface p-4">
          <h2 className="font-display text-base font-medium">Phong bì</h2>
          {details.envelopes.length === 0 && (
            <p className="text-sm text-muted">
              Khoản gửi này không có phong bì nào, toàn bộ là tiền tự do.
            </p>
          )}
          {details.envelopes.map((envelope, id) => {
            const meta = CATEGORY_META[envelope.category.tag];
            const Icon = meta.Icon;
            const expired = isEnvelopeExpired(envelope, nowSecs);
            return (
              <div
                key={id}
                className="flex flex-col gap-2 rounded-lg border border-border-strong p-3"
              >
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-2 text-sm font-medium">
                    <Icon className="h-4 w-4 text-accent" aria-hidden="true" />
                    {meta.label}
                  </span>
                  <span
                    className={`text-xs ${expired ? "text-danger" : "text-muted"}`}
                  >
                    {expired ? "Đã hết hạn" : `Hạn: ${formatDate(envelope.expires_at)}`}
                  </span>
                </div>
                <p className="tabular font-mono text-sm text-foreground">
                  Số dư: {envelope.balance.toString()}
                </p>

                {isReceiver && !details.isRefunded && envelope.balance > 0n && (
                  <div className="flex flex-col gap-2">
                    <input
                      type="text"
                      placeholder="Địa chỉ merchant (C...)"
                      value={redeemInputs[id]?.merchant ?? ""}
                      onChange={(e) =>
                        setRedeemInputs((prev) => ({
                          ...prev,
                          [id]: { ...prev[id], merchant: e.target.value },
                        }))
                      }
                      className="min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-sm text-foreground focus:border-accent focus:outline-none"
                    />
                    <input
                      type="number"
                      inputMode="numeric"
                      placeholder="Số tiền chi"
                      value={redeemInputs[id]?.amount ?? ""}
                      onChange={(e) =>
                        setRedeemInputs((prev) => ({
                          ...prev,
                          [id]: { ...prev[id], amount: e.target.value },
                        }))
                      }
                      className="tabular min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-sm text-foreground focus:border-accent focus:outline-none"
                    />
                    <button
                      type="button"
                      onClick={() => handleRedeem(id)}
                      disabled={busy(redeemStatus) || expired}
                      className="min-h-11 rounded-full bg-accent px-4 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
                    >
                      {busy(redeemStatus) ? "Đang xử lý…" : "Chi tại merchant"}
                    </button>
                  </div>
                )}
              </div>
            );
          })}
          {redeemError && <p className="text-xs text-danger">{redeemError}</p>}
          <TxStatusView status={redeemStatus} />
        </div>
      )}

      {/* Tiền tự do */}
      {details.isFunded && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-4">
          <h2 className="font-display text-base font-medium">Tiền tự do</h2>
          <p className="tabular font-mono text-sm text-foreground">
            {details.freeCash.toString()}
          </p>
          {isReceiver && !details.isRefunded && details.freeCash > 0n && (
            <div className="flex flex-col gap-2">
              <input
                type="number"
                inputMode="numeric"
                placeholder="Số tiền muốn rút"
                value={withdrawAmount}
                onChange={(e) => setWithdrawAmount(e.target.value)}
                className="tabular min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono text-base text-foreground focus:border-accent focus:outline-none"
              />
              {withdrawError && (
                <p className="text-xs text-danger">{withdrawError}</p>
              )}
              <button
                type="button"
                onClick={handleWithdraw}
                disabled={busy(withdrawStatus)}
                className="min-h-11 rounded-full bg-accent px-4 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong disabled:opacity-50"
              >
                {busy(withdrawStatus) ? "Đang xử lý…" : "Rút tiền tự do"}
              </button>
              <TxStatusView status={withdrawStatus} />
            </div>
          )}
        </div>
      )}

      {/* Quét phong bì hết hạn — permissionless */}
      {details.isFunded && !details.isRefunded && connectedAddress && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-4">
          <button
            type="button"
            onClick={handleSweep}
            disabled={busy(sweepStatus)}
            className="flex min-h-11 items-center justify-center gap-2 rounded-full border border-border-strong px-4 text-sm text-foreground hover:bg-surface-hover disabled:opacity-50"
          >
            <RefreshCw className="h-4 w-4" aria-hidden="true" />
            {busy(sweepStatus) ? "Đang xử lý…" : "Quét phong bì hết hạn"}
          </button>
          <p className="text-xs text-muted">
            Ai cũng có thể gọi thao tác này — phong bì hết hạn luôn chuyển
            thành tiền tự do cho người nhận, không bao giờ hoàn về người gửi.
          </p>
          <TxStatusView status={sweepStatus} />
        </div>
      )}

      {/* Hoàn tiền — chỉ người gửi, trong 24h */}
      {details.isFunded && !details.isRefunded && isSender && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-4">
          {withinRefundWindow ? (
            <button
              type="button"
              onClick={handleRefund}
              disabled={busy(refundStatus)}
              className="min-h-11 rounded-full border border-border-strong px-4 text-sm text-foreground hover:bg-surface-hover disabled:opacity-50"
            >
              {busy(refundStatus) ? "Đang xử lý…" : "Hoàn tiền (trong 24h)"}
            </button>
          ) : (
            <p className="text-xs text-muted">
              Đã quá 24 giờ kể từ lúc nạp tiền — không thể hoàn tiền nữa.
            </p>
          )}
          <TxStatusView status={refundStatus} />
        </div>
      )}

      {/* Hoạt động gần đây — cảm nhận realtime */}
      {activity.length > 0 && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-4">
          <h2 className="font-display text-base font-medium">
            Hoạt động gần đây
          </h2>
          <ul className="flex flex-col gap-1.5">
            {activity.map((entry) => (
              <li key={entry.id} className="text-xs text-muted">
                {entry.message}
              </li>
            ))}
          </ul>
        </div>
      )}
      {eventsError && (
        <p className="text-xs text-danger">
          Không cập nhật được sự kiện mới: {eventsError} (sẽ tự thử lại)
        </p>
      )}
    </div>
  );
}
