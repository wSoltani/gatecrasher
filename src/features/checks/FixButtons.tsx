import { ArrowSquareOut, DownloadSimple, MagnifyingGlass } from "@phosphor-icons/react";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useGame } from "@/app/context";
import { useLibrary, useLibraryActions, showError } from "@/app/library";
import { Button } from "@/components/ui/button";
import { toast } from "@/components/ui/toast";
import { fixDone, fixLabel, nameOf } from "@/lib/copy";
import { call } from "@/lib/ipc";
import {
  KNOWN_WORKSHOP_IDS,
  nexusSearchUrl,
  openUrl,
  openWorkshopPage,
  openWorkshopSearch,
} from "@/lib/links";
import type { Finding, Fix } from "@/lib/types";
import { useWorkshop } from "@/screens/get/workshop";

import { usePatchProgress } from "./patch";

function keepLabel(
  fix: Extract<Fix, { kind: "keepCopy" }>,
  version: string | null | undefined,
): string {
  return version ? `Keep ${version}` : fixLabel(fix);
}

type Patch = Extract<Fix, { kind: "epicPatch" | "patchTextures" }>;

/** Patching reads and rewrites large package files, which takes from seconds to minutes. */
function PatchButton({ finding, fix }: { finding: Finding; fix: Patch }) {
  const actions = useLibraryActions();
  const [busy, setBusy] = useState(false);
  const [progress, forget] = usePatchProgress(fix.kind === "patchTextures" ? fix.key : null);
  const patch = () => {
    setBusy(true);
    forget();
    void actions.fix(fix, fixDone(fix, finding)).finally(() => setBusy(false));
  };
  const percent =
    progress && progress.total > 0 ? Math.floor((progress.done / progress.total) * 100) : null;
  return (
    <Button size="sm" className="tabular-nums" disabled={busy} onClick={patch}>
      {busy ? (percent === null ? "Patching…" : `Patching ${percent}%`) : fixLabel(fix)}
    </Button>
  );
}

/** One button per way to fix a finding. `onLeave` runs when a fix moves to another screen. */
export function FixButtons({ finding, onLeave }: { finding: Finding; onLeave?: () => void }) {
  const { data: library } = useLibrary();
  const actions = useLibraryActions();
  const navigate = useNavigate();
  const steam = useGame().store === "steam";
  const mods = library?.mods ?? [];

  /** Steam copies subscribe on the Workshop page; other copies look the item up on GGNetwork. */
  const findOnWorkshop = (workshopId: number) => {
    if (steam) return void openWorkshopPage(workshopId, true).catch(showError);
    onLeave?.();
    void useWorkshop.getState().lookUp(String(workshopId));
    void navigate("/get/workshop");
  };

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
        const find = () =>
          known === undefined
            ? void openWorkshopSearch(nameOf(fix.name), steam).catch(showError)
            : findOnWorkshop(known);
        return [
          <Button key="workshop" size="sm" icon={MagnifyingGlass} onClick={find}>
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
            onClick={() => findOnWorkshop(fix.workshopId)}
          >
            Find on Workshop
          </Button>
        );
      case "epicPatch":
      case "patchTextures":
        return <PatchButton key={fix.kind} finding={finding} fix={fix} />;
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
