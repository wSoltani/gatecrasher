import { FolderOpen } from "@phosphor-icons/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { Button } from "@/components/ui/button";
import { TextField } from "@/components/ui/field";
import { EmptyState, ErrorBlock, Skeleton } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { day, editionName, storeName, time } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { BackupEntry } from "@/lib/types";

const LIMITS = { min: 1, max: 200 };

function KeepField() {
  const { settings, saveSettings } = useApp();
  const [text, setText] = useState(String(settings.backupsToKeep));
  const [error, setError] = useState<string>();

  const commit = () => {
    const count = Number(text);
    if (!Number.isInteger(count) || count < LIMITS.min || count > LIMITS.max) {
      setError(`Use a whole number from ${LIMITS.min} to ${LIMITS.max}`);
      return;
    }
    setError(undefined);
    if (count !== settings.backupsToKeep) void saveSettings({ backupsToKeep: count });
  };

  return (
    <TextField
      label="Backups to keep per file"
      className="w-[200px]"
      inputMode="numeric"
      value={text}
      error={error}
      onChange={(event) => setText(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => event.key === "Enter" && commit()}
    />
  );
}

export function BackupsSection() {
  const { games } = useApp();
  const client = useQueryClient();
  const backups = useQuery({ queryKey: ["backups"], queryFn: () => call("backups") });

  const restore = (backup: BackupEntry) =>
    call("restore_backup", { backupId: backup.id })
      .then(() => {
        void client.invalidateQueries({ queryKey: ["library"] });
        void client.invalidateQueries({ queryKey: ["backups"] });
        void client.invalidateQueries({ queryKey: ["config"] });
        toast(`Restored ${backup.fileName}`);
      })
      .catch(showError);

  const owner = (backup: BackupEntry) => {
    const game = games.find((each) => each.id === backup.gameId);
    return game ? `${editionName(game.edition)} on ${storeName(game.store)}` : null;
  };

  return (
    <>
      <KeepField />
      {backups.isError ? (
        <ErrorBlock>{errorText(reportOf(backups.error))}</ErrorBlock>
      ) : !backups.data ? (
        <Skeleton className="h-24 w-full" />
      ) : backups.data.length === 0 ? (
        <EmptyState
          icon={FolderOpen}
          title="No backups yet"
          description="Gatecrasher backs up a config file before it changes it."
        />
      ) : (
        <div className="flex flex-col border-t border-line">
          {backups.data.map((backup) => (
            <div
              key={backup.id}
              className="grid min-h-12 grid-cols-[150px_minmax(0,1fr)_auto] items-center gap-3 border-b border-line py-1.5"
            >
              <span className="text-13 text-fg-2">
                {day(backup.at)}, {time(backup.at)}
              </span>
              <div className="flex min-w-0 flex-col gap-0.5">
                <Mono className="truncate text-13 text-fg">{backup.fileName}</Mono>
                <span className="truncate text-12 leading-4 text-fg-muted">
                  {[owner(backup), backup.pristine ? "As it was before Gatecrasher" : null]
                    .filter(Boolean)
                    .join(" – ")}
                </span>
              </div>
              <div className="flex items-center gap-1.5">
                <Button size="sm" onClick={() => void restore(backup)}>
                  Restore
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  icon={FolderOpen}
                  onClick={() => call("reveal_path", { path: backup.stored }).catch(showError)}
                >
                  Open folder
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
}
