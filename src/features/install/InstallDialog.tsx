import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { Icon } from "@phosphor-icons/react";
import { CheckCircle, FileZip, Folder, Info, Warning } from "@phosphor-icons/react";
import { type ReactNode, useEffect, useState } from "react";

import { useApp, useGame } from "@/app/context";
import { showError, useLibraryActions } from "@/app/library";
import { type InstallSource, useUi } from "@/app/store";
import { Dot } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/choice";
import { Dialog } from "@/components/ui/dialog";
import { ErrorBlock, ModArt, Progress, Spinner } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";
import { changeText, errorText, nameOf } from "@/lib/copy";
import { bytes, bytesOf, editionName, fileName, plural } from "@/lib/format";
import { call, files, listen, reportOf } from "@/lib/ipc";
import { CORE_DLC_NAMES } from "@/lib/links";
import type { AppEvent, ErrorReport, InstallPlan, InstallStep, PlannedMod } from "@/lib/types";

import { ARCHIVE_EXTENSIONS } from "./pick";

const isArchive = (name: string) =>
  ARCHIVE_EXTENSIONS.some((extension) => name.toLowerCase().endsWith(`.${extension}`));

function Note({
  icon: Glyph,
  tone = "muted",
  action,
  children,
}: {
  icon: Icon;
  tone?: "muted" | "warn" | "accent";
  action?: ReactNode;
  children: ReactNode;
}) {
  const tones = { muted: "text-fg-muted", warn: "text-warn", accent: "text-accent" };
  return (
    <div className="flex min-h-6 items-center gap-2 text-13 leading-[18px] text-fg-2">
      <Glyph
        size={16}
        weight={tone === "warn" ? "fill" : "regular"}
        className={`shrink-0 ${tones[tone]}`}
      />
      <span className="grow" data-selectable>
        {children}
      </span>
      {action}
    </div>
  );
}

interface Choice {
  replace: boolean;
  elsewhere: boolean;
}

function PlannedRow({
  mod,
  choice,
  onChoice,
}: {
  mod: PlannedMod;
  choice: Choice;
  onChoice: (choice: Choice) => void;
}) {
  const game = useGame();
  const { games } = useApp();
  const other = games.find((each) => each.id === mod.otherGame);
  const target = choice.elsewhere && other ? other : game;

  const download = (dlcName: string) =>
    call("download_core_mod", { dlcName })
      .then(() => toast(`Downloading ${nameOf(dlcName)}`))
      .catch(showError);

  return (
    <div className="flex flex-col gap-2.5 rounded-lg border border-line-2 p-3">
      <div className="flex items-center gap-3">
        <ModArt width={64} height={38} />
        <div className="flex min-w-0 grow flex-col gap-[3px]">
          <span className="truncate text-14 font-medium text-fg" title={mod.title}>
            {mod.title}
          </span>
          <span className="flex items-center gap-2 text-12 text-fg-faint">
            <Mono className="truncate text-fg-faint">{mod.dlcName}</Mono>
            <Dot />
            <span className="shrink-0">{editionName(target.edition)}</span>
            <Dot />
            <span className="shrink-0">{bytes(mod.size)}</span>
          </span>
        </div>
      </div>
      {mod.archiveFolder && (
        <Note icon={Folder}>
          Installs as <Mono className="text-fg">{mod.dlcName}</Mono>
        </Note>
      )}
      {other &&
        (choice.elsewhere ? (
          <Note icon={CheckCircle} tone="accent">
            Installs in {editionName(other.edition)}
          </Note>
        ) : (
          <Note
            icon={Warning}
            tone="warn"
            action={
              <Button size="sm" onClick={() => onChoice({ ...choice, elsewhere: true })}>
                Install there instead
              </Button>
            }
          >
            This mod is for {editionName(other.edition)}
          </Note>
        ))}
      {mod.needs.map((need) => (
        <Note
          key={need}
          icon={Warning}
          tone="warn"
          action={
            CORE_DLC_NAMES.includes(need.toLowerCase()) && (
              <Button variant="link" size="sm" onClick={() => void download(need)}>
                Download from GitHub
              </Button>
            )
          }
        >
          Needs {nameOf(need)}, which isn’t installed
        </Note>
      ))}
      {mod.installed && (
        <>
          <Note icon={Info}>Already installed</Note>
          <Checkbox
            className="pl-6"
            checked={choice.replace}
            onCheckedChange={(replace) => onChoice({ ...choice, replace })}
            label="Replace the installed copy"
            description="The old copy goes to the recycle area"
          />
        </>
      )}
    </div>
  );
}

type InstallProgress = Extract<AppEvent, { type: "install" }>;

const STEPS: Record<InstallStep, string> = {
  unpacking: "Unpacking",
  copying: "Copying",
  keepingArchive: "Keeping the archive",
  checking: "Checking the textures",
  finishing: "Finishing",
};

interface PlanFormProps {
  source: InstallSource;
  plan: InstallPlan;
  failure: ErrorReport | null;
  /** The archive is being opened again after a failed install. */
  reopening: boolean;
  onFailed: (report: ErrorReport) => void;
  onClose: () => void;
}

function PlanForm({ source, plan, failure, reopening, onFailed, onClose }: PlanFormProps) {
  const game = useGame();
  const { settings, saveSettings } = useApp();
  const client = useQueryClient();
  const actions = useLibraryActions();
  const [choices, setChoices] = useState<Record<string, Choice>>({});
  const [turnOn, setTurnOn] = useState(settings.turnOnAfterInstall);
  const [keepArchive, setKeepArchive] = useState(settings.keepArchives);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [stopping, setStopping] = useState(false);
  const archive = isArchive(plan.sourceName);
  const finishing = progress?.step === "finishing";

  useEffect(() => {
    const stop = listen((event) => {
      if (event.type === "install" && event.token === plan.token) setProgress(event);
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [plan.token]);

  const choiceOf = (mod: PlannedMod): Choice =>
    choices[mod.dlcName] ?? { replace: true, elsewhere: false };
  const chosen = plan.mods.filter((mod) => !mod.installed || choiceOf(mod).replace);
  const blocked = chosen.some((mod) => mod.otherGame !== null && !choiceOf(mod).elsewhere);

  const install = async () => {
    setBusy(true);
    try {
      const outcome = await call("install", {
        gameId: game.id,
        request: {
          token: plan.token,
          mods: chosen.map((mod) => ({
            dlcName: mod.dlcName,
            replace: mod.installed !== null,
            gameId: choiceOf(mod).elsewhere ? mod.otherGame : null,
          })),
          turnOn,
          keepArchive: archive && keepArchive,
          source:
            source.origin === "manual" && chosen.some((mod) => mod.workshopId !== null)
              ? "workshop"
              : source.origin,
          version: source.version ?? null,
        },
      });
      void saveSettings({
        turnOnAfterInstall: turnOn,
        keepArchives: archive ? keepArchive : settings.keepArchives,
      });
      void actions.apply(
        async () => outcome,
        changeText({ kind: "installed", mods: chosen.map((mod) => mod.title) }),
      );
      for (const key of ["waiting", "mod-counts", "core-mods"])
        void client.invalidateQueries({ queryKey: [key] });
      const installed = chosen.map((mod) => mod.dlcName.toLowerCase());
      useUi
        .getState()
        .offerPatches(
          outcome.library.mods
            .filter(
              (mod) => mod.misplacedTextures > 0 && installed.includes(mod.dlcName.toLowerCase()),
            )
            .map(({ key, title }) => ({ key, title })),
        );
      onClose();
    } catch (error) {
      const report = reportOf(error);
      if (report.kind === "cancelled") return onClose();
      onFailed(report);
      setBusy(false);
      setProgress(null);
      setStopping(false);
    }
  };

  const stop = () => {
    setStopping(true);
    void call("cancel_install", { token: plan.token }).catch(() => undefined);
  };

  const count = plural(chosen.length, "mod");
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      width={600}
      dismissible={false}
      title={`Install ${plural(plan.mods.length, "mod")}`}
      description={<Mono className="text-fg-muted">{plan.sourceName}</Mono>}
      footer={
        <>
          <Button
            variant="ghost"
            onClick={busy ? stop : onClose}
            disabled={busy && (stopping || finishing)}
          >
            Cancel
          </Button>
          <Button
            variant="primary"
            onClick={() => void install()}
            disabled={busy || reopening || blocked || chosen.length === 0}
          >
            {busy ? "Installing" : `Install ${count}`}
          </Button>
        </>
      }
    >
      {plan.mods.map((mod) => (
        <PlannedRow
          key={mod.dlcName}
          mod={mod}
          choice={choiceOf(mod)}
          onChoice={(choice) => setChoices((current) => ({ ...current, [mod.dlcName]: choice }))}
        />
      ))}
      <div className="flex flex-col gap-2 pt-1">
        <Checkbox checked={turnOn} onCheckedChange={setTurnOn} label="Turn on after install" />
        {archive && (
          <Checkbox
            checked={keepArchive}
            onCheckedChange={setKeepArchive}
            label="Keep the original archive"
          />
        )}
      </div>
      {busy && (
        <div className="flex flex-col gap-2" role="status">
          <div className="flex items-center justify-between text-13 leading-[18px] text-fg-2">
            <span>
              {stopping ? "Stopping" : STEPS[progress?.step ?? (archive ? "unpacking" : "copying")]}
            </span>
            {progress && !finishing && (
              <span className="text-fg-muted tabular-nums">
                {bytesOf(progress.done, progress.total)}
              </span>
            )}
          </div>
          <Progress
            value={
              finishing ? 100 : ((progress?.done ?? 0) / Math.max(progress?.total ?? 0, 1)) * 100
            }
            label="Install progress"
          />
        </div>
      )}
      {failure && <ErrorBlock>{errorText(failure)}</ErrorBlock>}
    </Dialog>
  );
}

function FailedDialog({
  source,
  report,
  onClose,
}: {
  source: InstallSource;
  report: ErrorReport;
  onClose: () => void;
}) {
  const replaceInstall = useUi((state) => state.replaceInstall);
  const titles: Partial<Record<ErrorReport["kind"], string>> = {
    noMod: "Nothing to install",
    archive: "Can’t open this archive",
  };

  const chooseAnother = async () => {
    const path = await files.pick({
      title: "Choose a mod archive",
      extensions: ARCHIVE_EXTENSIONS,
    });
    if (path) replaceInstall({ ...source, path });
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      width={520}
      title={titles[report.kind] ?? "Can’t install this"}
      description={<Mono className="text-fg-muted">{fileName(source.path)}</Mono>}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" icon={FileZip} onClick={() => void chooseAnother()}>
            Choose another file
          </Button>
        </>
      }
    >
      <ErrorBlock>{errorText(report)}</ErrorBlock>
    </Dialog>
  );
}

function InstallFlow({ source }: { source: InstallSource }) {
  const game = useGame();
  const closeInstall = useUi((state) => state.closeInstall);
  const [failure, setFailure] = useState<ErrorReport | null>(null);

  const plan = useQuery({
    queryKey: ["install-plan", game.id, source.path],
    queryFn: () => call("inspect_install", { gameId: game.id, source: source.path }),
    staleTime: Infinity,
    gcTime: 0,
  });

  if (plan.isError)
    return <FailedDialog source={source} report={reportOf(plan.error)} onClose={closeInstall} />;

  if (!plan.data) {
    return (
      <Dialog
        open
        onOpenChange={(open) => !open && closeInstall()}
        width={520}
        dismissible={false}
        title="Opening the archive"
        description={<Mono className="text-fg-muted">{fileName(source.path)}</Mono>}
      >
        <div className="flex items-center gap-2 text-14 text-fg-2" role="status">
          <Spinner />
          Looking for mods in it
        </div>
      </Dialog>
    );
  }

  const token = plan.data.token;
  return (
    <PlanForm
      source={source}
      plan={plan.data}
      failure={failure}
      reopening={plan.isFetching}
      onFailed={(report) => {
        setFailure(report);
        // A failed install uses up what was unpacked, so the archive is opened again for the next try.
        if (report.kind !== "gameRunning") void plan.refetch();
      }}
      onClose={() => {
        closeInstall();
        void call("cancel_install", { token }).catch(() => undefined);
      }}
    />
  );
}

/** Shows what an archive or folder holds and installs what the person picks. */
export function InstallDialog() {
  const source = useUi((state) => state.installs[0]);
  return source ? <InstallFlow key={source.path} source={source} /> : null;
}
