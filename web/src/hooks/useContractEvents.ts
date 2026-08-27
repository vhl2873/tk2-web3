"use client";

import { useEffect, useRef, useState } from "react";
import { scValToNative } from "@stellar/stellar-sdk";

import { server } from "@/lib/soroban";

const DEFAULT_POLL_INTERVAL_MS = 4000;

export interface ContractEvent {
  id: string;
  ledger: number;
  /** Các phần topic đã decode sang giá trị JS (topic đầu thường là tên sự kiện, vd "contrib"). */
  topic: unknown[];
  /** Dữ liệu sự kiện đã decode sang giá trị JS. */
  data: unknown;
}

export interface UseContractEventsOptions {
  contractId: string;
  /** Ledger bắt đầu poll (thường là ledger hiện tại lúc mount, hoặc ledger lúc deploy). */
  startLedger: number;
  /**
   * Lọc topic theo đúng format của `rpc.getEvents` (mảng các mảng base64
   * XDR, `"*"` là wildcard cho 1 vị trí). Nên `useMemo` giá trị này ở nơi
   * gọi — truyền literal mới mỗi lần render sẽ làm effect reset lại poll.
   */
  topics?: string[][];
  pollIntervalMs?: number;
}

export interface UseContractEventsResult {
  events: ContractEvent[];
  /** Ledger mới nhất đã quét tới — dùng làm mốc hiển thị/debug. */
  lastLedger: number;
  error: string | null;
}

export function useContractEvents({
  contractId,
  startLedger,
  topics,
  pollIntervalMs = DEFAULT_POLL_INTERVAL_MS,
}: UseContractEventsOptions): UseContractEventsResult {
  const [events, setEvents] = useState<ContractEvent[]>([]);
  const [lastLedger, setLastLedger] = useState(startLedger);
  const [error, setError] = useState<string | null>(null);

  // Ledger để poll ở lần TIẾP THEO — dùng ref (không phải state) để tránh
  // closure cũ trong callback của setInterval đọc phải giá trị lastLedger lỗi thời.
  const nextLedgerRef = useRef(startLedger);

  // Reset state khi contractId/startLedger đổi (hook được dùng lại cho
  // campaign khác). Làm NGAY TRONG LÚC RENDER theo pattern "Adjusting state
  // when a prop changes" của React — KHÔNG làm trong effect, vì setState
  // đồng bộ ngay đầu effect gây một lượt render thừa
  // (react-hooks/set-state-in-effect).
  const resetKey = `${contractId}:${startLedger}`;
  const [prevResetKey, setPrevResetKey] = useState(resetKey);
  if (prevResetKey !== resetKey) {
    setPrevResetKey(resetKey);
    setEvents([]);
    setLastLedger(startLedger);
    setError(null);
  }

  useEffect(() => {
    // Mutate ref chỉ được phép trong effect/event handler, không phải lúc
    // render (react-hooks/refs) — nên đặt ở đây, không gộp vào khối reset
    // state phía trên.
    nextLedgerRef.current = startLedger;

    let cancelled = false;

    const poll = async () => {
      try {
        const response = await server.getEvents({
          filters: [{ type: "contract", contractIds: [contractId], topics }],
          startLedger: nextLedgerRef.current,
          limit: 100,
        });
        if (cancelled) return;

        setError(null);
        if (response.events.length > 0) {
          const decoded: ContractEvent[] = response.events.map((e) => ({
            id: e.id,
            ledger: e.ledger,
            topic: e.topic.map((t) => scValToNative(t)),
            data: scValToNative(e.value),
          }));
          setEvents((prev) => [...prev, ...decoded]);
        }

        // Lần poll kế tiếp bắt đầu từ ledger tiếp theo lần này đã quét tới,
        // tránh lấy trùng sự kiện đã có.
        nextLedgerRef.current = response.latestLedger + 1;
        setLastLedger(response.latestLedger);
      } catch (err) {
        if (!cancelled) {
          setError(
            err instanceof Error ? err.message : "Không lấy được sự kiện contract.",
          );
        }
      }
    };

    poll(); // gọi ngay lần đầu, không chờ hết chu kỳ đầu tiên
    const interval = setInterval(poll, pollIntervalMs);

    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [contractId, startLedger, topics, pollIntervalMs]);

  return { events, lastLedger, error };
}
