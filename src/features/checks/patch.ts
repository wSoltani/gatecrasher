import { useEffect, useState } from "react";

import { listen } from "@/lib/ipc";
import type { AppEvent } from "@/lib/types";

type PatchProgress = Extract<AppEvent, { type: "patch" }>;

/** How far the patching of one mod has got, and a way to forget an earlier run. */
export function usePatchProgress(key: string | null) {
  const [progress, setProgress] = useState<PatchProgress | null>(null);

  useEffect(() => {
    if (key === null) return;
    const stop = listen((event) => {
      if (event.type === "patch" && event.key === key) setProgress(event);
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [key]);

  return [progress, () => setProgress(null)] as const;
}
