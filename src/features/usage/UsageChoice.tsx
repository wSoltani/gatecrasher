import { ArrowSquareOut } from "@phosphor-icons/react";

import { showError } from "@/app/library";
import { useUsageData } from "@/app/usage";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { USAGE } from "@/lib/copy";
import { openUrl, PRIVACY_URL } from "@/lib/links";

/** The usage data switch with what it sends, for the first page a new person sees. */
export function UsageChoice() {
  const [on, set] = useUsageData();
  return (
    <div className="flex flex-col gap-2 rounded-lg border border-line bg-sidebar px-4 py-3.5">
      <div className="flex items-center justify-between gap-3">
        <span className="text-14 leading-5 font-semibold text-fg">Send usage data</span>
        <Switch label="Send usage data" checked={on} onCheckedChange={(next) => void set(next)} />
      </div>
      <p className="m-0 text-13 leading-5 text-fg-muted">{USAGE.summary}</p>
      <Button
        variant="link"
        size="sm"
        trailingIcon={ArrowSquareOut}
        className="-ml-[7px] self-start"
        onClick={() => openUrl(PRIVACY_URL).catch(showError)}
      >
        Terms & Privacy
      </Button>
    </div>
  );
}
