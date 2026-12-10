import { ArrowSquareOut } from "@phosphor-icons/react";
import { useState } from "react";

import { showError } from "@/app/library";
import { useUsageData } from "@/app/usage";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { UsageReportDialog } from "@/features/usage/UsageReportDialog";
import { USAGE } from "@/lib/copy";
import { openUrl, PRIVACY_URL } from "@/lib/links";

import { Row } from "../parts";

export function UsageSection() {
  const [on, set] = useUsageData();
  const [reportOpen, setReportOpen] = useState(false);

  return (
    <div className="flex flex-col">
      <Row
        label="Usage data"
        actions={
          <Switch label="Send usage data" checked={on} onCheckedChange={(next) => void set(next)} />
        }
      >
        Send usage data
      </Row>
      <Row
        label="What is sent"
        actions={
          <Button size="sm" onClick={() => setReportOpen(true)}>
            See the report
          </Button>
        }
      >
        {USAGE.sent}
      </Row>
      <Row label="What isn’t sent">{USAGE.notSent}</Row>
      <Row label="When">{USAGE.when}</Row>
      <Row label="Turning it off">{USAGE.turningOff}</Row>
      <Row
        label="More"
        actions={
          <Button
            size="sm"
            icon={ArrowSquareOut}
            onClick={() => openUrl(PRIVACY_URL).catch(showError)}
          >
            Terms & Privacy
          </Button>
        }
      >
        Why it’s collected, where it goes and how long it’s kept
      </Row>
      <UsageReportDialog open={reportOpen} onOpenChange={setReportOpen} sending={on} />
    </div>
  );
}
