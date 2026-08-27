import Link from "next/link";

import CampaignCard from "@/components/CampaignCard";
import { listCampaigns } from "@/lib/registry";

// Danh sách campaign đọc thẳng từ registry mỗi lần vào trang — không cache
// tĩnh lúc build, vì dữ liệu on-chain thay đổi liên tục.
export const dynamic = "force-dynamic";

export default async function Home() {
  let campaigns: Awaited<ReturnType<typeof listCampaigns>> = [];
  let configError: string | null = null;

  try {
    campaigns = await listCampaigns();
  } catch (err) {
    configError =
      err instanceof Error ? err.message : "Không tải được danh sách campaign.";
  }

  return (
    <div className="flex flex-1 flex-col">
      <section className="starfield border-b border-border px-4 py-12 sm:py-16">
        <div className="mx-auto flex max-w-3xl flex-col items-start gap-4">
          <span className="font-mono text-xs tracking-[0.2em] text-accent uppercase">
            Soroban · Stellar Testnet
          </span>
          <h1 className="font-display text-4xl leading-[1.05] font-medium tracking-tight text-balance sm:text-5xl">
            Gây quỹ minh bạch, từng lumen một.
          </h1>
          <p className="max-w-lg text-base text-muted">
            Mỗi khoản đóng góp là một giao dịch trên chuỗi — không trung
            gian, không thể chỉnh sửa, hoàn tiền tự động nếu chiến dịch
            không đạt mục tiêu.
          </p>
          <Link
            href="/campaign/new"
            className="mt-2 flex min-h-11 items-center rounded-full bg-accent px-6 text-sm font-medium text-accent-contrast transition-colors hover:bg-accent-strong"
          >
            + Tạo campaign
          </Link>
        </div>
      </section>

      <section className="flex flex-1 flex-col gap-5 px-4 py-8">
        <h2 className="font-display text-xl font-medium tracking-tight">
          Chiến dịch đang hoạt động
        </h2>

        {configError && (
          <p className="rounded-lg border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
            {configError}
          </p>
        )}

        {!configError && campaigns.length === 0 && (
          <p className="text-muted">
            Chưa có campaign nào. Hãy là người đầu tiên tạo campaign!
          </p>
        )}

        {campaigns.length > 0 && (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
            {campaigns.map((c) => (
              <CampaignCard key={c.address} campaign={c} />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
