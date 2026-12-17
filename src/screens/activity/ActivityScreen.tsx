import { useInfiniteQuery } from "@tanstack/react-query";
import type { Icon } from "@phosphor-icons/react";
import {
  ArrowCounterClockwise,
  CheckCircle,
  ClockCounterClockwise,
  Copy,
  DownloadSimple,
  FileText,
  FolderOpen,
  ToggleLeft,
  ToggleRight,
  Trash,
  UsersThree,
  WarningCircle,
  Wrench,
} from "@phosphor-icons/react";
import { Fragment, type ReactNode } from "react";

import { showError, useLibraryActions } from "@/app/library";
import { type DownloadJob, useUi } from "@/app/store";
import { Page, PageScroll } from "@/components/shell/Page";
import { Button } from "@/components/ui/button";
import { EmptyState, ErrorBlock, Progress, Skeleton } from "@/components/ui/surfaces";
import { PageHead } from "@/components/ui/text";
import { changeText, errorText } from "@/lib/copy";
import { cn } from "@/lib/cn";
import { day, time } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { Activity, Change } from "@/lib/types";

const PAGE = 50;
const NAMED = 3;

const ICONS: Record<Change["kind"], Icon> = {
  installed: CheckCircle,
  removed: Trash,
  restored: ArrowCounterClockwise,
  turnedOn: ToggleRight,
  turnedOff: ToggleLeft,
  flagAdded: Wrench,
  profileSwitched: UsersThree,
  profileDeleted: UsersThree,
  profileImported: DownloadSimple,
  downloaded: DownloadSimple,
  epicPatched: Wrench,
  settingsReset: ArrowCounterClockwise,
  settingsRestored: ClockCounterClockwise,
  texturesPatched: Wrench,
  duplicateResolved: Copy,
  configSaved: FileText,
  configRestored: FileText,
  backupRestored: ClockCounterClockwise,
  recycleEmptied: Trash,
};

/** The mods behind "Removed 3 mods", named when there are few enough to read. */
function namesOf(change: Change): string | null {
  if (!("mods" in change) || typeof change.mods === "number" || change.mods.length < 2) return null;
  const shown = change.mods.slice(0, NAMED).join(", ");
  const more = change.mods.length - NAMED;
  return more > 0 ? `${shown} and ${more} more` : shown;
}

function Row({
  icon: Glyph,
  tone,
  text,
  sub,
  when,
  children,
}: {
  icon: Icon;
  tone?: "accent" | "danger";
  text: string;
  sub?: ReactNode;
  when: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex min-h-[60px] items-center gap-3.5 border-b border-line py-2">
      <span
        className={cn(
          "flex size-8 shrink-0 items-center justify-center rounded-md bg-raised",
          tone === "accent" ? "text-accent" : tone === "danger" ? "text-danger" : "text-fg-muted",
        )}
      >
        <Glyph size={16} weight={tone === "danger" ? "fill" : "regular"} />
      </span>
      <div className="flex min-w-0 grow flex-col gap-1" data-selectable>
        <span className="text-14 text-fg">{text}</span>
        {sub}
      </div>
      <span className="w-[90px] shrink-0 text-right text-13 text-fg-faint">{when}</span>
      <div className="flex w-[180px] shrink-0 items-center justify-end gap-1.5">{children}</div>
    </div>
  );
}

function DayTitle({ children }: { children: string }) {
  return (
    <h2 className="m-0 mt-3 text-13 leading-5 font-semibold text-fg-muted first:mt-0">
      {children}
    </h2>
  );
}

function DownloadRow({ job }: { job: DownloadJob }) {
  const dismiss = useUi((state) => state.dismissDownload);
  if (job.status === "running") {
    const percent = job.total ? Math.round((job.received / job.total) * 100) : 0;
    return (
      <Row
        icon={DownloadSimple}
        tone="accent"
        text={`Downloading ${job.name} from GitHub`}
        when="Now"
        sub={
          <div className="flex items-center gap-2.5">
            <Progress value={percent} label={`Downloading ${job.name}`} className="w-[280px]" />
            <span className="text-13 text-fg-muted tabular-nums">{percent}%</span>
          </div>
        }
      >
        <Button size="sm" onClick={() => call("cancel_download", { id: job.id }).catch(showError)}>
          Cancel
        </Button>
      </Row>
    );
  }
  return (
    <Row
      icon={WarningCircle}
      tone="danger"
      text={
        job.status === "cancelled"
          ? `Cancelled the download of ${job.name}`
          : `Couldn’t download ${job.name} from GitHub`
      }
      when="Now"
      sub={job.message && <span className="text-13 text-fg-faint">{job.message}</span>}
    >
      <Button variant="ghost" size="sm" onClick={() => dismiss(job.id)}>
        Dismiss
      </Button>
    </Row>
  );
}

function ActivityRow({ entry, onUndo }: { entry: Activity; onUndo: () => void }) {
  const names = namesOf(entry.change);

  const openBackup = async () => {
    try {
      const backup = (await call("backups")).find((each) => each.id === entry.backupId);
      if (backup) await call("reveal_path", { path: backup.stored });
    } catch (error) {
      showError(error);
    }
  };

  return (
    <Row
      icon={ICONS[entry.change.kind]}
      tone={entry.change.kind === "installed" ? "accent" : undefined}
      text={changeText(entry.change)}
      when={time(entry.at)}
      sub={names && <span className="truncate text-13 text-fg-faint">{names}</span>}
    >
      {entry.undone ? (
        <span className="text-13 text-fg-faint">Undone</span>
      ) : entry.canUndo ? (
        <Button size="sm" onClick={onUndo}>
          Undo
        </Button>
      ) : (
        entry.backupId !== null && (
          <Button variant="ghost" size="sm" icon={FolderOpen} onClick={() => void openBackup()}>
            Open backup
          </Button>
        )
      )}
    </Row>
  );
}

export function ActivityScreen() {
  const downloads = useUi((state) => state.downloads);
  const { undo } = useLibraryActions();
  const activity = useInfiniteQuery({
    queryKey: ["activity"],
    queryFn: ({ pageParam }) => call("activity", { before: pageParam, limit: PAGE }),
    initialPageParam: null as number | null,
    getNextPageParam: (last) =>
      last.length === PAGE ? (last[last.length - 1]?.id ?? undefined) : undefined,
  });
  const entries = activity.data?.pages.flat() ?? [];
  const empty = activity.isSuccess && entries.length === 0 && downloads.length === 0;

  return (
    <Page>
      <PageHead
        title="Activity"
        description={empty ? undefined : "What Gatecrasher is doing and has done, newest first."}
      />
      {activity.isError ? (
        <ErrorBlock>{errorText(reportOf(activity.error))}</ErrorBlock>
      ) : empty ? (
        <EmptyState
          icon={ClockCounterClockwise}
          title="Downloads and installs show up here"
          description="So do removes, profile switches and every config write, with Undo where it can be undone."
        />
      ) : (
        <PageScroll>
          <div className="flex max-w-[1000px] flex-col">
            {downloads.length > 0 && <DayTitle>Now</DayTitle>}
            {downloads.map((job) => (
              <DownloadRow key={job.id} job={job} />
            ))}
            {activity.isPending &&
              [0, 1, 2, 3].map((index) => (
                <div
                  key={index}
                  aria-hidden
                  className="flex min-h-[60px] items-center gap-3.5 border-b border-line"
                >
                  <Skeleton className="size-8 rounded-md" />
                  <Skeleton className="h-3.5" style={{ width: `${30 + index * 8}%` }} />
                </div>
              ))}
            {entries.map((entry, index) => {
              const label = day(entry.at);
              const previous = entries[index - 1];
              return (
                <Fragment key={entry.id}>
                  {(!previous || day(previous.at) !== label) && <DayTitle>{label}</DayTitle>}
                  <ActivityRow entry={entry} onUndo={() => void undo(entry.id)} />
                </Fragment>
              );
            })}
            {activity.hasNextPage && (
              <Button
                variant="ghost"
                className="mt-3 self-start"
                disabled={activity.isFetchingNextPage}
                onClick={() => void activity.fetchNextPage()}
              >
                Show older
              </Button>
            )}
          </div>
        </PageScroll>
      )}
    </Page>
  );
}
