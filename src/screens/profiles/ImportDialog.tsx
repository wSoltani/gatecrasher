import { useQuery } from "@tanstack/react-query";
import { CheckCircle, Warning } from "@phosphor-icons/react";
import { useState } from "react";

import { useGame } from "@/app/context";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { ErrorBlock, Spinner } from "@/components/ui/surfaces";
import { Mono, Text } from "@/components/ui/text";
import { errorText } from "@/lib/copy";
import { fileName, plural } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { Profile, ProfileFile } from "@/lib/types";

interface ImportDialogProps {
  file: string;
  onClose: () => void;
  onChooseAnother: () => void;
  onImported: (profile: Profile, addedToWaiting: number) => void;
}

function ModTable({ mods }: { mods: ProfileFile["mods"] }) {
  return (
    <div role="table" aria-label="Mods in this profile" className="flex flex-col">
      {mods.map((mod) => (
        <div
          key={mod.dlcName}
          role="row"
          className="grid min-h-10 grid-cols-[minmax(0,1fr)_120px_130px] items-center gap-3 border-b border-line"
        >
          <span role="cell" className="truncate text-14 text-fg">
            {mod.title}
          </span>
          <span role="cell">
            {mod.workshopId !== null ? (
              <Mono className="text-fg-faint">{mod.workshopId}</Mono>
            ) : (
              <span className="text-12 text-fg-muted">No Workshop ID</span>
            )}
          </span>
          <span
            role="cell"
            className={`flex items-center gap-1.5 text-13 ${mod.installed ? "text-fg-2" : "text-warn-fg"}`}
          >
            {mod.installed ? (
              <CheckCircle size={16} className="shrink-0 text-accent" />
            ) : (
              <Warning size={16} className="shrink-0 text-warn" />
            )}
            {mod.installed ? "Installed" : "Missing"}
          </span>
        </div>
      ))}
    </div>
  );
}

/** Shows what a shared profile holds before it is saved here. */
export function ImportDialog({ file, onClose, onChooseAnother, onImported }: ImportDialogProps) {
  const game = useGame();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const shared = useQuery({
    queryKey: ["profile-file", game.id, file],
    queryFn: () => call("read_profile_file", { gameId: game.id, file }),
    gcTime: 0,
  });
  const name = <Mono className="text-fg-muted">{fileName(file)}</Mono>;

  if (shared.isError) {
    return (
      <Dialog
        open
        onOpenChange={(open) => !open && onClose()}
        width={520}
        title="Can’t import this profile"
        description={name}
        footer={
          <>
            <Button variant="ghost" onClick={onClose}>
              Cancel
            </Button>
            <Button variant="primary" onClick={onChooseAnother}>
              Choose another file
            </Button>
          </>
        }
      >
        <ErrorBlock>
          Couldn’t read this profile file. It may be from a newer version of Gatecrasher or not a
          profile at all.
        </ErrorBlock>
      </Dialog>
    );
  }

  if (!shared.data) {
    return (
      <Dialog
        open
        onOpenChange={(open) => !open && onClose()}
        width={520}
        title="Reading the profile"
        description={name}
      >
        <div className="flex items-center gap-2 text-14 text-fg-2" role="status">
          <Spinner />
          Checking which of its mods you have
        </div>
      </Dialog>
    );
  }

  const { mods } = shared.data;
  const missing = mods.filter((mod) => !mod.installed);
  const findable = missing.filter((mod) => mod.workshopId !== null).length;

  const save = async (addMissing: boolean) => {
    setBusy(true);
    setFailure(null);
    try {
      onImported(
        await call("import_profile", { gameId: game.id, file, addMissing }),
        addMissing ? findable : 0,
      );
    } catch (error) {
      setFailure(errorText(reportOf(error)));
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      width={640}
      title={`Import ${shared.data.name}`}
      description={name}
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          {findable > 0 && (
            <Button onClick={() => void save(true)} disabled={busy}>
              Import and add {findable} missing to the Workshop list
            </Button>
          )}
          <Button variant="primary" onClick={() => void save(false)} disabled={busy}>
            Import
          </Button>
        </>
      }
    >
      <Text>
        {plural(mods.length, "mod")}.{" "}
        {missing.length === 0
          ? "All of them are installed."
          : `${mods.length - missing.length} ${mods.length - missing.length === 1 ? "is" : "are"} installed and ${missing.length} ${missing.length === 1 ? "is" : "are"} missing.`}
      </Text>
      <ModTable mods={[...missing, ...mods.filter((mod) => mod.installed)]} />
      {failure && <ErrorBlock>{failure}</ErrorBlock>}
    </Dialog>
  );
}
