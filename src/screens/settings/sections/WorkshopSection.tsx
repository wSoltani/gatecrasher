import { useQuery } from "@tanstack/react-query";

import { Button } from "@/components/ui/button";
import { WORKSHOP_PROBLEMS } from "@/lib/copy";
import { day, time } from "@/lib/format";
import { call } from "@/lib/ipc";
import { KNOWN_WORKSHOP_IDS } from "@/lib/links";

import { Row, StatusLine } from "../parts";

const PROBE_ID = KNOWN_WORKSHOP_IDS.x2wotccommunityhighlander ?? 1134256495;

export function WorkshopSection() {
  const probe = useQuery({
    queryKey: ["workshop-status"],
    queryFn: async () => (await call("workshop_item", { workshopId: PROBE_ID })).problem,
    enabled: false,
    retry: false,
    staleTime: Infinity,
    gcTime: Infinity,
  });
  const checked = Math.max(probe.dataUpdatedAt, probe.errorUpdatedAt) / 1000;
  const when = `checked ${day(checked).toLowerCase()} at ${time(checked)}`;
  const down = probe.isError || probe.data === "notResponding";

  return (
    <div className="flex flex-col">
      <Row
        label="Download service"
        description="Looks up Workshop mods and gives a download link to open in your browser"
      >
        GGNetwork
      </Row>
      <Row
        label="Last status"
        actions={
          <Button size="sm" disabled={probe.isFetching} onClick={() => void probe.refetch()}>
            Test now
          </Button>
        }
      >
        {probe.isFetching ? (
          <span role="status">Testing</span>
        ) : !checked ? (
          "Not tested yet"
        ) : down ? (
          <StatusLine tone="bad" className="text-14">
            Not responding, {when}
          </StatusLine>
        ) : probe.data === "dailyLimit" ? (
          <StatusLine tone="bad" className="text-14">
            {WORKSHOP_PROBLEMS.dailyLimit}
          </StatusLine>
        ) : (
          <StatusLine className="text-14">Responding, {when}</StatusLine>
        )}
      </Row>
    </div>
  );
}
