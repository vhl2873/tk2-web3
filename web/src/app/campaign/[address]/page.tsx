import { notFound } from "next/navigation";

import CampaignDetail from "@/components/CampaignDetail";
import { getCampaignDetails } from "@/lib/campaign";
import { server } from "@/lib/soroban";

export const dynamic = "force-dynamic";

export default async function CampaignDetailPage(
  props: PageProps<"/campaign/[address]">,
) {
  const { address } = await props.params;

  let details;
  let startLedger: number;
  try {
    const [d, ledger] = await Promise.all([
      getCampaignDetails(address),
      server.getLatestLedger(),
    ]);
    details = d;
    startLedger = ledger.sequence;
  } catch {
    notFound();
  }

  return (
    <CampaignDetail
      address={address}
      initialDetails={details}
      startLedger={startLedger}
    />
  );
}
