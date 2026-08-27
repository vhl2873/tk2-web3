"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { TransactionBuilder } from "@stellar/stellar-sdk";

import { NETWORK_PASSPHRASE } from "@/lib/config";
import { type ContractName, mapError } from "@/lib/errors";
import { explorerTxUrl, server } from "@/lib/soroban";
import { signTransactionXdr } from "@/lib/wallet";

export type TxState = "idle" | "signing" | "pending" | "success" | "error";

const DEFAULT_POLL_INTERVAL_MS = 2000;

export interface UseTxStatusResult {
  state: TxState;
  hash: string | null;
  /** Link Stellar Expert cho transaction, có ngay khi đã gửi (không cần chờ xác nhận). */
  explorerUrl: string | null;
  errorMessage: string | null;
  /**
   * Ký (qua ví) rồi gửi một transaction XDR đã được prepare (đã simulate,
   * đã gắn footprint/resource fee — việc đó là trách nhiệm của caller,
   * `submit` chỉ ký + gửi + theo dõi kết quả). Chuyển qua lần lượt
   * signing → pending → success | error.
   */
  submit: (preparedXdr: string, signerAddress: string) => Promise<void>;
  /** Đưa hook về trạng thái idle, dừng polling nếu đang chạy dở. */
  reset: () => void;
}

export function useTxStatus(
  contract?: ContractName,
  pollIntervalMs: number = DEFAULT_POLL_INTERVAL_MS,
): UseTxStatusResult {
  const [state, setState] = useState<TxState>("idle");
  const [hash, setHash] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const intervalRef = useRef<ReturnType<typeof setInterval> | null>(null);

  const clearPolling = useCallback(() => {
    if (intervalRef.current !== null) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
  }, []);

  // Dọn dẹp interval khi component unmount giữa lúc đang pending.
  useEffect(() => clearPolling, [clearPolling]);

  const reset = useCallback(() => {
    clearPolling();
    setState("idle");
    setHash(null);
    setErrorMessage(null);
  }, [clearPolling]);

  const pollTransaction = useCallback(
    (txHash: string) => {
      intervalRef.current = setInterval(async () => {
        try {
          const response = await server.getTransaction(txHash);
          if (response.status === "NOT_FOUND") {
            return; // chưa có kết quả, tiếp tục poll ở lần sau
          }
          clearPolling();
          if (response.status === "SUCCESS") {
            setState("success");
          } else {
            setState("error");
            setErrorMessage(
              mapError(new Error("Transaction thất bại trên mạng"), contract),
            );
          }
        } catch (err) {
          clearPolling();
          setState("error");
          setErrorMessage(mapError(err, contract));
        }
      }, pollIntervalMs);
    },
    [clearPolling, contract, pollIntervalMs],
  );

  const submit = useCallback(
    async (preparedXdr: string, signerAddress: string) => {
      clearPolling();
      setErrorMessage(null);
      setHash(null);
      setState("signing");

      let signedXdr: string;
      try {
        signedXdr = await signTransactionXdr(preparedXdr, signerAddress);
      } catch (err) {
        setState("error");
        setErrorMessage(mapError(err, contract));
        return;
      }

      setState("pending");
      try {
        const tx = TransactionBuilder.fromXDR(signedXdr, NETWORK_PASSPHRASE);
        const result = await server.sendTransaction(tx);

        if (result.status === "ERROR") {
          setState("error");
          setErrorMessage(
            mapError(new Error("Gửi transaction thất bại"), contract),
          );
          return;
        }

        setHash(result.hash);
        pollTransaction(result.hash);
      } catch (err) {
        setState("error");
        setErrorMessage(mapError(err, contract));
      }
    },
    [clearPolling, contract, pollTransaction],
  );

  return {
    state,
    hash,
    explorerUrl: hash ? explorerTxUrl(hash) : null,
    errorMessage,
    submit,
    reset,
  };
}
