import { ChartBar } from "@phosphor-icons/react";
import { useState } from "react";

import { useApp } from "@/app/context";
import { useUsageData } from "@/app/usage";
import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { USAGE } from "@/lib/copy";

import { UsageReportDialog } from "./UsageReportDialog";

/** Asks someone who set Gatecrasher up before usage data existed, once, before any is sent. */
export function UsageNotice() {
  const { settings } = useApp();
  const [, set] = useUsageData();
  const [reportOpen, setReportOpen] = useState(false);
  if (settings.usageDataShown) return null;

  return (
    <>
      <Bar
        icon={ChartBar}
        actions={
          <>
            <Button variant="ghost" size="sm" onClick={() => setReportOpen(true)}>
              See the report
            </Button>
            <Button size="sm" onClick={() => void set(false)}>
              Turn it off
            </Button>
            <Button size="sm" onClick={() => void set(true)}>
              Keep it on
            </Button>
          </>
        }
      >
        {USAGE.notice}
      </Bar>
      <UsageReportDialog open={reportOpen} onOpenChange={setReportOpen} sending />
    </>
  );
}
