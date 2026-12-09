import { useState } from "react";

import { showError } from "@/app/library";
import { useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Text } from "@/components/ui/text";
import { call } from "@/lib/ipc";

/** Release notes as a list when they are written as one, else as paragraphs. */
function Notes({ notes }: { notes: string }) {
  const lines = notes
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const bullets = lines.filter((line) => /^[-*•]\s+/.test(line));

  if (bullets.length !== lines.length) {
    return lines.map((line, index) => <Text key={index}>{line}</Text>);
  }
  return (
    <ul className="m-0 flex flex-col gap-1.5 pl-[18px]">
      {bullets.map((line, index) => (
        <li key={index} className="text-14 leading-5 text-fg-2" data-selectable>
          {line.replace(/^[-*•]\s+/, "")}
        </li>
      ))}
    </ul>
  );
}

export function UpdateDialog() {
  const update = useUi((state) => state.update);
  const open = useUi((state) => state.updateOpen);
  const setOpen = useUi((state) => state.setUpdateOpen);
  const [busy, setBusy] = useState(false);

  if (!update) return null;

  const install = async () => {
    setBusy(true);
    try {
      await call("install_update");
    } catch (error) {
      showError(error);
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !busy && setOpen(next)}
      width={520}
      title={`Update to ${update.version}`}
      footer={
        <>
          <Button variant="ghost" onClick={() => setOpen(false)} disabled={busy}>
            Later
          </Button>
          <Button variant="primary" onClick={() => void install()} disabled={busy}>
            {busy ? "Downloading the update" : "Restart and update"}
          </Button>
        </>
      }
    >
      {update.notes ? (
        <Notes notes={update.notes} />
      ) : (
        <Text>This version has no release notes.</Text>
      )}
    </Dialog>
  );
}
