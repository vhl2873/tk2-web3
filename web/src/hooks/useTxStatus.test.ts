import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mockGetTransaction = vi.fn();
const mockSendTransaction = vi.fn();

vi.mock("@/lib/soroban", () => ({
  server: {
    getTransaction: (...args: unknown[]) => mockGetTransaction(...args),
    sendTransaction: (...args: unknown[]) => mockSendTransaction(...args),
  },
  explorerTxUrl: (hash: string) =>
    `https://stellar.expert/explorer/testnet/tx/${hash}`,
}));

const mockSignTransactionXdr = vi.fn();

vi.mock("@/lib/wallet", () => ({
  signTransactionXdr: (...args: unknown[]) => mockSignTransactionXdr(...args),
}));

vi.mock("@stellar/stellar-sdk", () => ({
  TransactionBuilder: {
    fromXDR: vi.fn(() => ({})),
  },
}));

const { useTxStatus } = await import("./useTxStatus");

describe("useTxStatus", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockGetTransaction.mockReset();
    mockSendTransaction.mockReset();
    mockSignTransactionXdr.mockReset();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("bắt đầu ở trạng thái idle", () => {
    const { result } = renderHook(() => useTxStatus());
    expect(result.current.state).toBe("idle");
    expect(result.current.hash).toBeNull();
    expect(result.current.explorerUrl).toBeNull();
    expect(result.current.errorMessage).toBeNull();
  });

  it("đi qua pending rồi success khi ký và gửi thành công, poll tới khi có kết quả", async () => {
    mockSignTransactionXdr.mockResolvedValue("signed-xdr");
    mockSendTransaction.mockResolvedValue({
      status: "PENDING",
      hash: "abc123",
    });
    mockGetTransaction
      .mockResolvedValueOnce({ status: "NOT_FOUND" })
      .mockResolvedValueOnce({ status: "SUCCESS" });

    const { result } = renderHook(() => useTxStatus());

    await act(async () => {
      await result.current.submit("unsigned-xdr", "GADDR");
    });

    expect(result.current.state).toBe("pending");
    expect(result.current.hash).toBe("abc123");
    expect(result.current.explorerUrl).toBe(
      "https://stellar.expert/explorer/testnet/tx/abc123",
    );

    // Lần poll đầu: NOT_FOUND -> vẫn pending.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000);
    });
    expect(mockGetTransaction).toHaveBeenCalledTimes(1);
    expect(result.current.state).toBe("pending");

    // Lần poll thứ 2: SUCCESS -> dừng lại ở success.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000);
    });
    expect(result.current.state).toBe("success");
    expect(mockGetTransaction).toHaveBeenCalledTimes(2);

    // Không poll thêm sau khi đã xong.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mockGetTransaction).toHaveBeenCalledTimes(2);
  });

  it("chuyển sang error khi người dùng từ chối ký, không gửi transaction", async () => {
    mockSignTransactionXdr.mockRejectedValue(
      new Error("User declined access"),
    );

    const { result } = renderHook(() => useTxStatus());

    await act(async () => {
      await result.current.submit("unsigned-xdr", "GADDR");
    });

    expect(result.current.state).toBe("error");
    expect(result.current.errorMessage).toBe(
      "Bạn đã huỷ thao tác trong ví (từ chối ký hoặc đóng hộp thoại).",
    );
    expect(mockSendTransaction).not.toHaveBeenCalled();
  });

  it("chuyển sang error khi getTransaction trả FAILED", async () => {
    mockSignTransactionXdr.mockResolvedValue("signed-xdr");
    mockSendTransaction.mockResolvedValue({
      status: "PENDING",
      hash: "abc123",
    });
    mockGetTransaction.mockResolvedValue({ status: "FAILED" });

    const { result } = renderHook(() => useTxStatus());
    await act(async () => {
      await result.current.submit("unsigned-xdr", "GADDR");
    });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000);
    });
    expect(result.current.state).toBe("error");
  });

  it("dừng poll sau khi unmount (không gọi thêm getTransaction)", async () => {
    mockSignTransactionXdr.mockResolvedValue("signed-xdr");
    mockSendTransaction.mockResolvedValue({
      status: "PENDING",
      hash: "abc123",
    });
    mockGetTransaction.mockResolvedValue({ status: "NOT_FOUND" });

    const { result, unmount } = renderHook(() => useTxStatus());
    await act(async () => {
      await result.current.submit("unsigned-xdr", "GADDR");
    });

    const callsBeforeUnmount = mockGetTransaction.mock.calls.length;
    unmount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mockGetTransaction.mock.calls.length).toBe(callsBeforeUnmount);
  });

  it("reset() đưa về idle và dừng poll đang chạy dở", async () => {
    mockSignTransactionXdr.mockResolvedValue("signed-xdr");
    mockSendTransaction.mockResolvedValue({
      status: "PENDING",
      hash: "abc123",
    });
    mockGetTransaction.mockResolvedValue({ status: "NOT_FOUND" });

    const { result } = renderHook(() => useTxStatus());
    await act(async () => {
      await result.current.submit("unsigned-xdr", "GADDR");
    });

    act(() => {
      result.current.reset();
    });
    expect(result.current.state).toBe("idle");
    expect(result.current.hash).toBeNull();

    const callsBeforeReset = mockGetTransaction.mock.calls.length;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mockGetTransaction.mock.calls.length).toBe(callsBeforeReset);
  });
});
