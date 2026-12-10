import { useUi } from "@/app/store";
import { files } from "@/lib/ipc";
import type { Source } from "@/lib/types";

export const ARCHIVE_EXTENSIONS = ["zip", "7z", "rar"];

/** Asks for a mod archive and opens the Install dialog for it. */
export async function pickArchive(origin: Source = "manual"): Promise<void> {
  const path = await files.pick({ title: "Choose a mod archive", extensions: ARCHIVE_EXTENSIONS });
  if (path) useUi.getState().openInstall({ path, origin });
}

/** Asks for a folder with a mod in it and opens the Install dialog for it. */
export async function pickModFolder(): Promise<void> {
  const path = await files.pickFolder("Choose a mod folder");
  if (path) useUi.getState().openInstall({ path, origin: "manual" });
}
