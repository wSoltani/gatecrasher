import { FileZip } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { useLocation } from "react-router";

import { useUi } from "@/app/store";
import { fileName } from "@/lib/format";
import { files } from "@/lib/ipc";

/** Lets a mod archive or folder be dropped anywhere on the window. */
export function DropOverlay() {
  const [over, setOver] = useState<string[] | null>(null);
  const onNexus = useLocation().pathname.startsWith("/get/nexus");

  useEffect(() => {
    const stop = files.onDrop(({ phase, paths }) => {
      if (phase === "over") return setOver(paths);
      setOver(null);
      if (phase !== "drop") return;
      for (const path of paths)
        useUi.getState().openInstall({ path, origin: onNexus ? "nexus" : "manual" });
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [onNexus]);

  if (!over) return null;

  return (
    <div
      className="fixed inset-x-0 top-(--window-bar) bottom-0 z-[70] animate-fade-in bg-scrim"
      role="status"
    >
      <div className="absolute inset-6 flex flex-col items-center justify-center gap-3 rounded-xl border-2 border-dashed border-accent">
        <FileZip size={48} className="text-accent" />
        <span className="font-display text-32 leading-9 font-bold text-fg">Drop to install</span>
        {over.length > 0 && (
          <span className="font-mono text-13 text-fg-2">
            {over.length === 1 ? fileName(over[0] ?? "") : `${over.length} files`}
          </span>
        )}
      </div>
    </div>
  );
}
