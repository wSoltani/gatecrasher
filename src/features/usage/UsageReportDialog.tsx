import { useQuery } from "@tanstack/react-query";

import { Dialog } from "@/components/ui/dialog";
import { ErrorBlock, Skeleton } from "@/components/ui/surfaces";
import { errorText } from "@/lib/copy";
import { call, reportOf } from "@/lib/ipc";

/** The usage report as it would be sent right now, word for word. */
export function UsageReportDialog({
  open,
  onOpenChange,
  sending,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  sending: boolean;
}) {
  const report = useQuery({
    queryKey: ["usage-report"],
    queryFn: () => call("usage_report"),
    enabled: open,
    gcTime: 0,
  });

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      width={520}
      title="Usage report"
      description={
        sending
          ? "This is everything a report holds right now."
          : "Usage data is off, so nothing is sent. This is what a report would hold."
      }
    >
      {report.isError ? (
        <ErrorBlock>{errorText(reportOf(report.error))}</ErrorBlock>
      ) : report.data ? (
        <pre
          className="m-0 overflow-x-auto rounded-md border border-line bg-sidebar p-3.5 font-mono text-12 leading-[18px] text-fg-2"
          data-selectable
        >
          {JSON.stringify(report.data, null, 2)}
        </pre>
      ) : (
        <Skeleton className="h-[164px] w-full rounded-md" />
      )}
    </Dialog>
  );
}
