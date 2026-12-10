import { ArrowSquareOut, DownloadSimple, MagnifyingGlass } from "@phosphor-icons/react";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useLibrary, useLibraryActions, showError } from "@/app/library";
import { Button } from "@/components/ui/button";
import { toast } from "@/components/ui/toast";
import { fixDone, fixLabel, nameOf } from "@/lib/copy";
import { call } from "@/lib/ipc";
import { KNOWN_WORKSHOP_IDS, nexusSearchUrl, openUrl, openWorkshopSearch } from "@/lib/links";
import type { Finding, Fix } from "@/lib/types";
import { useWorkshop } from "@/screens/get/workshop";

function keepLabel(
  fix: Extract<Fix, { kind: "keepCopy" }>,
  version: string | null | undefined,
): string {
  return version ? `Keep ${version}` : fixLabel(fix);
}

/** Patching reads and rewrites the game's largest script packages, which takes a few seconds. */
function PatchButton({ finding }: { finding: Finding }) {
  const actions = useLibraryActions();
  const [busy, setBusy] = useState(false);
  const fix: Fix = { kind: "epicPatch" };
  const patch = () => {
    setBusy(true);
    void actions.fix(fix, fixDone(fix, finding)).finally(() => setBusy(false));
  };
  return (
    <Button size="sm" disabled={busy} onClick={patch}>
      {busy ? "Patching…" : fixLabel(fix)}
    </Button>
  );
}

/** One button per way to fix a finding. `onLeave` runs when a fix moves to another screen. */
export function FixButtons({ finding, onLeave }: { finding: Finding; onLeave?: () => void }) {
  const { data: library } = useLibrary();
  const actions = useLibraryActions();
  const navigate = useNavigate();
  const mods = library?.mods ?? [];

  return finding.fixes.map((fix) => {
    switch (fix.kind) {
      case "installCore":
        return (
          <Button
            key={fix.dlcName}
            size="sm"
            icon={DownloadSimple}
            onClick={() =>
              call("download_core_mod", { dlcName: fix.dlcName })
                .then(() => toast(`Downloading ${nameOf(fix.dlcName)}`))
                .catch(showError)
            }
          >
            {fixLabel(fix)}
          </Button>
        );
      case "find": {
        const known = KNOWN_WORKSHOP_IDS[fix.name.toLowerCase()];
        const findOnWorkshop = () => {
          if (known === undefined)
            return void openWorkshopSearch(nameOf(fix.name)).catch(showError);
          onLeave?.();
          void useWorkshop.getState().lookUp(String(known));
          void navigate("/get/workshop");
        };
        return [
          <Button key="workshop" size="sm" icon={MagnifyingGlass} onClick={findOnWorkshop}>
            Find on Workshop
          </Button>,
          <Button
            key="nexus"
            size="sm"
            icon={ArrowSquareOut}
            onClick={() => openUrl(nexusSearchUrl(nameOf(fix.name))).catch(showError)}
          >
            Find on Nexus
          </Button>,
        ];
      }
      case "workshop":
        return (
          <Button
            key={fix.workshopId}
            size="sm"
            icon={MagnifyingGlass}
            onClick={() => {
              onLeave?.();
              void useWorkshop.getState().lookUp(String(fix.workshopId));
              void navigate("/get/workshop");
            }}
          >
            Find on Workshop
          </Button>
        );
      case "epicPatch":
        return <PatchButton key={fix.kind} finding={finding} />;
      default: {
        const label =
          fix.kind === "keepCopy"
            ? keepLabel(fix, mods.find((mod) => mod.key === fix.key)?.version)
            : fixLabel(fix, finding);
        return (
          <Button
            key={`${fix.kind}:${"key" in fix ? fix.key : ""}`}
            size="sm"
            onClick={() => void actions.fix(fix, fixDone(fix, finding))}
          >
            {label}
          </Button>
        );
      }
    }
  });
}
