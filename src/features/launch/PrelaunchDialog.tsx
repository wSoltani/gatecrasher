import { CheckCircle, Play, Warning } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { FixButtons } from "@/features/checks/FixButtons";
import { findingText } from "@/lib/copy";
import { plural } from "@/lib/format";
import type { Finding } from "@/lib/types";

interface PrelaunchDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  findings: Finding[];
  onLaunch: () => void;
}

export function PrelaunchDialog({ open, onOpenChange, findings, onLaunch }: PrelaunchDialogProps) {
  const close = () => onOpenChange(false);
  const launch = () => {
    close();
    onLaunch();
  };
  const clear = findings.length === 0;

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      width={600}
      title={
        clear
          ? "No problems left"
          : `${plural(findings.length, "problem")} may stop your mods loading`
      }
      footer={
        <>
          <Button variant="ghost" onClick={close}>
            Cancel
          </Button>
          {clear ? (
            <Button variant="primary" icon={Play} iconWeight="fill" onClick={launch}>
              Launch
            </Button>
          ) : (
            <Button icon={Play} onClick={launch}>
              Launch anyway
            </Button>
          )}
        </>
      }
    >
      {clear && (
        <div className="flex items-center gap-2.5 text-14 text-fg-2">
          <CheckCircle size={18} className="shrink-0 text-accent" />
          Your mods are ready to play
        </div>
      )}
      {findings.map((finding) => (
        <div
          key={finding.id}
          className="flex items-start gap-2.5 rounded-lg border border-line-2 p-3"
        >
          <Warning size={18} weight="fill" className="mt-px shrink-0 text-warn" />
          <div className="flex grow flex-col gap-2.5">
            <span className="text-14 leading-5 text-fg" data-selectable>
              {findingText(finding)}
            </span>
            {finding.fixes.length > 0 && (
              <div className="flex flex-wrap gap-2">
                <FixButtons finding={finding} onLeave={close} />
              </div>
            )}
          </div>
        </div>
      ))}
    </Dialog>
  );
}
