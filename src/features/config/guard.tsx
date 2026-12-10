import { useEffect, useState } from "react";
import { useBlocker } from "react-router";
import { create } from "zustand";

import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { plural } from "@/lib/format";

export interface Unsaved {
  file: string;
  title: string;
  changes: number;
  /** Resolves to whether the file was saved. */
  save: () => Promise<boolean>;
}

interface Pending {
  proceed: () => void;
  cancel?: () => void;
}

interface GuardState {
  unsaved: Unsaved | null;
  pending: Pending | null;
  setUnsaved: (unsaved: Unsaved | null) => void;
  setPending: (pending: Pending | null) => void;
}

const useGuard = create<GuardState>((set) => ({
  unsaved: null,
  pending: null,
  setUnsaved: (unsaved) => set({ unsaved }),
  setPending: (pending) => set({ pending }),
}));

export const setUnsaved = (unsaved: Unsaved | null) => useGuard.getState().setUnsaved(unsaved);

/** Runs an action that would drop config edits, after asking what to do with them when there are any. */
export function guarded(proceed: () => void) {
  const { unsaved, setPending } = useGuard.getState();
  if (unsaved) setPending({ proceed });
  else proceed();
}

/** Asks before unsaved config edits are lost, also when the person goes to another screen. */
export function UnsavedDialog() {
  const unsaved = useGuard((state) => state.unsaved);
  const pending = useGuard((state) => state.pending);
  const setPending = useGuard((state) => state.setPending);
  const [saving, setSaving] = useState(false);
  const blocker = useBlocker(unsaved !== null);

  useEffect(() => {
    if (blocker.state === "blocked")
      setPending({ proceed: blocker.proceed, cancel: blocker.reset });
  }, [blocker, setPending]);

  if (!pending || !unsaved) return null;

  const keepEditing = () => {
    pending.cancel?.();
    setPending(null);
  };
  const leave = () => {
    setUnsaved(null);
    setPending(null);
    pending.proceed();
  };
  const save = async () => {
    setSaving(true);
    const saved = await unsaved.save();
    setSaving(false);
    if (saved) leave();
    else keepEditing();
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !saving && keepEditing()}
      width={480}
      title={`Save changes to ${unsaved.file}?`}
      description={`You changed ${plural(unsaved.changes, "setting")} in ${unsaved.title}. Saving backs up the file first.`}
      footer={
        <>
          <Button variant="ghost" onClick={keepEditing} disabled={saving}>
            Keep editing
          </Button>
          <Button onClick={leave} disabled={saving}>
            Discard
          </Button>
          <Button variant="primary" onClick={() => void save()} disabled={saving}>
            Save
          </Button>
        </>
      }
    />
  );
}
