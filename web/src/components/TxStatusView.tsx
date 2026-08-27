import type { UseTxStatusResult } from "@/hooks/useTxStatus";

export default function TxStatusView({
  status,
}: {
  status: UseTxStatusResult;
}) {
  if (status.state === "idle") return null;

  return (
    <div className="text-xs">
      {status.state === "signing" && (
        <p className="text-muted">Đang chờ bạn ký trong ví…</p>
      )}
      {status.state === "pending" && (
        <p className="text-muted">Đang chờ mạng xác nhận…</p>
      )}
      {status.state === "success" && (
        <p className="text-success">
          Thành công!{" "}
          {status.explorerUrl && (
            <a
              href={status.explorerUrl}
              target="_blank"
              rel="noreferrer"
              className="underline underline-offset-2"
            >
              Xem trên Stellar Expert
            </a>
          )}
        </p>
      )}
      {status.state === "error" && (
        <p className="text-danger">{status.errorMessage}</p>
      )}
    </div>
  );
}
