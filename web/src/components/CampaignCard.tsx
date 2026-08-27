import Link from "next/link";

import { formatDate, shortenAddress } from "@/lib/format";
import type { CampaignInfo } from "@/lib/registry";

export default function CampaignCard({
  campaign,
}: {
  campaign: CampaignInfo;
}) {
  return (
    <Link
      href={`/campaign/${campaign.address}`}
      className="group flex min-h-24 flex-col gap-3 rounded-xl border border-border bg-surface p-4 transition-colors hover:border-accent/40 hover:bg-surface-hover"
    >
      <div className="flex items-center gap-2">
        <span className="text-accent transition-transform group-hover:scale-125">
          ✦
        </span>
        <span className="tabular break-all font-mono text-sm text-foreground">
          {shortenAddress(campaign.address, 6)}
        </span>
      </div>
      <span className="text-sm text-muted">
        Người tạo: {shortenAddress(campaign.creator)}
      </span>
      <span className="tabular text-xs text-muted/70">
        Tạo lúc: {formatDate(campaign.created_at)}
      </span>
    </Link>
  );
}
