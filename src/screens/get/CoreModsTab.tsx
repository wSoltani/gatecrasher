import { useQuery } from "@tanstack/react-query";
import { ArrowsClockwise, DownloadSimple } from "@phosphor-icons/react";
import { type ReactNode, useState } from "react";

import { useGame } from "@/app/context";
import { showError } from "@/app/library";
import { type DownloadJob, useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { ErrorBlock, ModArt, Progress, Skeleton } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { errorText } from "@/lib/copy";
import { call, reportOf } from "@/lib/ipc";
import type { CoreModStatus } from "@/lib/types";

const columns = "grid grid-cols-[minmax(0,1fr)_140px_140px_190px] items-center gap-4 px-3";

function Row({ children }: { children: ReactNode }) {
  return (
    <div role="row" className={`${columns} min-h-16 border-b border-line`}>
      {children}
    </div>
  );
}

function percent(job: DownloadJob): number {
  return job.total ? (job.received / job.total) * 100 : 0;
}

function Action({
  mod,
  job,
  onStart,
}: {
  mod: CoreModStatus;
  job: DownloadJob | undefined;
  onStart: () => void;
}) {
  if (job?.status === "running") {
    return (
      <div className="flex w-full items-center gap-2.5">
        <Progress value={percent(job)} label={`Downloading ${mod.name}`} />
        <Button size="sm" onClick={() => call("cancel_download", { id: job.id }).catch(showError)}>
          Cancel
        </Button>
      </div>
    );
  }
  if (!mod.latest) return null;
  if (mod.installed && !mod.updateAvailable)
    return <span className="text-13 text-fg-muted">Up to date</span>;
  return (
    <Button variant="primary" size="sm" icon={DownloadSimple} onClick={onStart}>
      {mod.installed ? `Update to ${mod.latest.version}` : `Install ${mod.latest.version}`}
    </Button>
  );
}

export function CoreModsTab() {
  const game = useGame();
  const downloads = useUi((state) => state.downloads);
  const [jobs, setJobs] = useState<Record<string, number>>({});
  const core = useQuery({
    queryKey: ["core-mods", game.id],
    queryFn: () => call("core_mods", { gameId: game.id }),
  });

  const start = async (dlcName: string) => {
    try {
      const id = await call("download_core_mod", { dlcName });
      setJobs((current) => ({ ...current, [dlcName]: id }));
    } catch (error) {
      showError(error);
    }
  };

  const unchecked = core.isError || core.data?.some((mod) => mod.error !== null);

  return (
    <div className="flex min-h-0 flex-col gap-4">
      <div role="table" aria-label="Core mods" className="flex flex-col">
        <div role="row" className={`${columns} border-b border-line pb-2 text-13 text-fg-faint`}>
          <span role="columnheader">Mod</span>
          <span role="columnheader">Installed</span>
          <span role="columnheader">Latest on GitHub</span>
          <span />
        </div>
        {core.isPending && (
          <Row>
            <div className="flex items-center gap-3.5">
              <Skeleton className="h-[50px] w-[84px]" />
              <div className="flex flex-col gap-2">
                <Skeleton className="h-3 w-[180px]" />
                <Skeleton className="h-2.5 w-[140px]" />
              </div>
            </div>
            <Skeleton className="h-3 w-[60px]" />
            <Skeleton className="h-3 w-[60px]" />
            <div className="flex justify-end">
              <Skeleton className="h-8 w-[110px] rounded-md" />
            </div>
          </Row>
        )}
        {core.data?.map((mod) => {
          const job = downloads.find((each) => each.id === jobs[mod.dlcName]);
          return (
            <Row key={mod.dlcName}>
              <div className="flex min-w-0 items-center gap-3.5">
                <ModArt />
                <div className="flex min-w-0 flex-col gap-1">
                  <span className="truncate text-14 font-medium text-fg">{mod.name}</span>
                  <Mono className="truncate text-fg-faint">{mod.dlcName}</Mono>
                </div>
              </div>
              <span className="text-14 text-fg-2">
                {mod.installed ? (mod.installedVersion ?? "Yes") : "Not installed"}
              </span>
              <span className={`text-14 ${mod.latest ? "text-fg-2" : "text-fg-faint"}`}>
                {mod.latest?.version ?? "Unknown"}
              </span>
              <div className="flex justify-end">
                <Action mod={mod} job={job} onStart={() => void start(mod.dlcName)} />
              </div>
            </Row>
          );
        })}
      </div>
      {downloads
        .filter((job) => job.status === "failed")
        .map((job) => (
          <ErrorBlock key={job.id}>
            Couldn’t download {job.name}. {job.message}
          </ErrorBlock>
        ))}
      {unchecked ? (
        <ErrorBlock
          actions={
            <Button
              size="sm"
              icon={ArrowsClockwise}
              disabled={core.isFetching}
              onClick={() => void core.refetch()}
            >
              Try again
            </Button>
          }
        >
          {core.isError
            ? errorText(reportOf(core.error))
            : "Couldn’t check GitHub for new releases. Check your connection, then try again."}
        </ErrorBlock>
      ) : (
        <span className="text-13 text-fg-muted">
          Gatecrasher downloads core mods from their GitHub releases, then opens the install step.
        </span>
      )}
    </div>
  );
}
