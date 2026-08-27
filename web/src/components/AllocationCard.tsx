import Link from "next/link";
import { SendHorizontal } from "lucide-react";

import type { AllocationInfo } from "@/lib/factory";
import { formatDate, shortenAddress } from "@/lib/format";

export default function AllocationCard({
  allocation,
}: {
  allocation: AllocationInfo;
}) {
  return (
    <Link
      href={`/send/${allocation.address}`}
      className="group flex min-h-24 flex-col gap-3 rounded-xl border border-border bg-surface p-4 transition-colors hover:border-accent/40 hover:bg-surface-hover"
    >
      <div className="flex items-center gap-2">
        <SendHorizontal
          className="h-4 w-4 text-accent transition-transform group-hover:scale-110"
          aria-hidden="true"
        />
        <span className="tabular break-all font-mono text-sm text-foreground">
          {shortenAddress(allocation.address, 6)}
        </span>
      </div>
      <span className="text-sm text-muted">
        Người gửi: {shortenAddress(allocation.sender)}
      </span>
      <span className="text-sm text-muted">
        Người nhận: {shortenAddress(allocation.receiver)}
      </span>
      <span className="tabular text-xs text-muted/70">
        Tạo lúc: {formatDate(allocation.created_at)}
      </span>
    </Link>
  );
}
