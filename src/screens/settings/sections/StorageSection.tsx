import { ArrowCounterClockwise, Trash } from "@phosphor-icons/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { ErrorBlock, Panel, Skeleton } from "@/components/ui/surfaces";
import { Switch } from "@/components/ui/switch";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { bytes, day, plural } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { Recycled, StorageSummary } from "@/lib/types";

import { Group } from "../parts";

const storageKey = ["storage"] as const;

export function StorageSection() {
  const { settings, saveSettings } = useApp();
  const client = useQueryClient();
  const storage = useQuery({ queryKey: storageKey, queryFn: () => call("storage_summary") });
  const [confirming, setConfirming] = useState<"archives" | "recycle" | null>(null);

  const apply = (work: Promise<StorageSummary>, done: string) =>
    work
      .then((summary) => {
        client.setQueryData(storageKey, summary);
        toast(done);
      })
      .catch(showError);

  if (storage.isError) return <ErrorBlock>{errorText(reportOf(storage.error))}</ErrorBlock>;
  if (!storage.data) return <Skeleton className="h-24 w-full" />;

  const { archives, archiveBytes, recycled, recycledBytes } = storage.data;
  const recycledCount = plural(recycled.length, "mod");

  const restore = (item: Recycled) =>
    apply(call("restore_recycled", { id: item.id }), `Restored ${item.title}`).then(() => {
      void client.invalidateQueries({ queryKey: ["library"] });
      void client.invalidateQueries({ queryKey: ["mod-counts"] });
      void client.invalidateQueries({ queryKey: ["activity"] });
    });

  const archiveCount = plural(archives, "archive");
  const confirm = {
    archives: {
      title: `Delete ${archiveCount} (${bytes(archiveBytes)})?`,
      description:
        "Installed mods stay as they are. To reinstall one, you’ll need its download again.",
      action: `Delete ${archiveCount}`,
      run: () => apply(call("clean_archives"), `Deleted ${archiveCount}`),
    },
    recycle: {
      title: `Permanently delete ${recycledCount} (${bytes(recycledBytes)})?`,
      description:
        "The mods in the recycle area will be deleted from this PC. This can’t be undone.",
      action: `Delete ${recycledCount}`,
      run: () => apply(call("empty_recycle"), `Deleted ${recycledCount}`),
    },
  };
  const asked = confirming && confirm[confirming];

  return (
    <>
      <Group title="Kept archives">
        <Panel className="flex items-center gap-4 px-4 py-3.5">
          <p className="m-0 grow text-14 leading-5 text-fg-2">
            {archives === 0 ? "No archives kept." : `${archiveCount}, ${bytes(archiveBytes)}.`} Used
            to reinstall a mod without downloading it again.
          </p>
          <Button disabled={archives === 0} onClick={() => setConfirming("archives")}>
            Delete archives
          </Button>
        </Panel>
        <label className="flex min-h-9 items-center justify-between gap-4 text-14 text-fg">
          Keep the archive when a mod is installed
          <Switch
            label="Keep the archive when a mod is installed"
            checked={settings.keepArchives}
            onCheckedChange={(keepArchives) => void saveSettings({ keepArchives })}
          />
        </label>
      </Group>
      <Group title="Recycle area">
        <div className="flex min-h-8 items-center justify-between gap-4">
          <span className="text-14 text-fg-2">
            {recycled.length === 0
              ? "Removed mods wait here so a removal can be undone."
              : `${recycledCount}, ${bytes(recycledBytes)}`}
          </span>
          {recycled.length > 0 && (
            <Button size="sm" icon={Trash} onClick={() => setConfirming("recycle")}>
              Empty recycle area
            </Button>
          )}
        </div>
        {recycled.length > 0 && (
          <div className="flex flex-col border-t border-line">
            {recycled.map((item) => (
              <div key={item.id} className="flex min-h-11 items-center gap-3 border-b border-line">
                <span className="min-w-0 grow truncate text-14 text-fg" title={item.title}>
                  {item.title}
                </span>
                <span className="text-13 text-fg-muted tabular-nums">{bytes(item.size)}</span>
                <span className="w-[110px] text-right text-13 text-fg-muted">
                  {day(item.removedAt)}
                </span>
                <Button
                  variant="ghost"
                  size="sm"
                  icon={ArrowCounterClockwise}
                  onClick={() => void restore(item)}
                >
                  Restore
                </Button>
              </div>
            ))}
          </div>
        )}
      </Group>
      <Dialog
        open={Boolean(asked)}
        onOpenChange={() => setConfirming(null)}
        width={480}
        title={asked ? asked.title : ""}
        description={asked ? asked.description : undefined}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirming(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              icon={Trash}
              onClick={() => {
                setConfirming(null);
                if (asked) void asked.run();
              }}
            >
              {asked ? asked.action : ""}
            </Button>
          </>
        }
      />
    </>
  );
}
