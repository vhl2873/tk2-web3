import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mockGetEvents = vi.fn();

vi.mock("@/lib/soroban", () => ({
  server: {
    getEvents: (...args: unknown[]) => mockGetEvents(...args),
  },
}));

vi.mock("@stellar/stellar-sdk", () => ({
  // Giả lập decode: trả thẳng "giá trị thô" đưa vào (test không quan tâm
  // ScVal thật, chỉ cần xác nhận hook có gọi decode và truyền dữ liệu đúng chỗ).
  scValToNative: (v: unknown) => v,
}));

const { useContractEvents } = await import("./useContractEvents");

describe("useContractEvents", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockGetEvents.mockReset();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("gọi getEvents ngay khi mount với startLedger ban đầu, không cần chờ 4s", async () => {
    mockGetEvents.mockResolvedValue({
      events: [],
      latestLedger: 100,
      cursor: "c1",
    });

    renderHook(() =>
      useContractEvents({ contractId: "CCONTRACT", startLedger: 50 }),
    );

    await act(async () => {
      await Promise.resolve();
    });

    expect(mockGetEvents).toHaveBeenCalledTimes(1);
    expect(mockGetEvents).toHaveBeenCalledWith(
      expect.objectContaining({ startLedger: 50 }),
    );
  });

  it("tích luỹ event decode được và tiến lastLedger lên latestLedger+1 cho lần poll sau", async () => {
    mockGetEvents
      .mockResolvedValueOnce({
        events: [
          { id: "e1", ledger: 55, topic: ["contrib"], value: { amount: 100 } },
        ],
        latestLedger: 60,
        cursor: "c1",
      })
      .mockResolvedValueOnce({
        events: [
          { id: "e2", ledger: 65, topic: ["contrib"], value: { amount: 200 } },
        ],
        latestLedger: 70,
        cursor: "c2",
      });

    const { result } = renderHook(() =>
      useContractEvents({ contractId: "CCONTRACT", startLedger: 50 }),
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.events).toHaveLength(1);
    expect(result.current.events[0]).toMatchObject({ id: "e1", ledger: 55 });
    expect(result.current.lastLedger).toBe(60);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(4000);
    });
    expect(mockGetEvents).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ startLedger: 61 }),
    );
    expect(result.current.events).toHaveLength(2);
    expect(result.current.events[1]).toMatchObject({ id: "e2", ledger: 65 });
    expect(result.current.lastLedger).toBe(70);
  });

  it("set error khi getEvents thất bại, không văng exception", async () => {
    mockGetEvents.mockRejectedValue(new Error("RPC lỗi"));

    const { result } = renderHook(() =>
      useContractEvents({ contractId: "CCONTRACT", startLedger: 50 }),
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.error).toBe("RPC lỗi");
  });

  it("dừng poll sau khi unmount (không gọi thêm getEvents)", async () => {
    mockGetEvents.mockResolvedValue({
      events: [],
      latestLedger: 100,
      cursor: "c1",
    });

    const { unmount } = renderHook(() =>
      useContractEvents({ contractId: "CCONTRACT", startLedger: 50 }),
    );
    await act(async () => {
      await Promise.resolve();
    });

    const callsBeforeUnmount = mockGetEvents.mock.calls.length;
    unmount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(20000);
    });
    expect(mockGetEvents.mock.calls.length).toBe(callsBeforeUnmount);
  });
});
