import { useQueries, useQuery } from "@tanstack/react-query";
import {
  Check,
  CheckCircle,
  DownloadSimple,
  FolderOpen,
  FolderPlus,
  UsersThree,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import { useCallback, useEffect, useState } from "react";

import { useApp } from "@/app/context";
import { chooseDataFolder, installsOf } from "@/app/games";
import { showError } from "@/app/library";
import { StoreBadge } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { ErrorBlock, ModArt, Panel, Progress, Skeleton, Spinner } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { GameFolders } from "@/features/games/GameFolders";
import { errorText, nameOf } from "@/lib/copy";
import { editionName, plural, storeName } from "@/lib/format";
import { call, files, listen, reportOf } from "@/lib/ipc";
import type { Edition, FoundInstall, Game, Store, WriteMethod, WriteTests } from "@/lib/types";

import { highlanderOf } from "../mods/tabs/relations";

const samePath = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

// Step 1

interface BadFolder {
  path: string;
  message: string;
}

export interface Finder {
  searching: boolean;
  installs: FoundInstall[];
  bad: BadFolder[];
  /** Whether a Mac copy still needs a data folder chosen before it can be added. */
  needsData: boolean;
  addFolder: () => Promise<void>;
  replaceBad: (path: string) => Promise<void>;
  chooseData: (root: string, edition: Edition) => Promise<void>;
}

/** Looks for copies of XCOM 2 in the three stores and keeps the folders the person adds by hand. */
export function useFinder(known: Game[]): Finder {
  const detected = useQuery({
    queryKey: ["detect"],
    queryFn: () => call("detect_installs"),
    staleTime: Infinity,
  });
  const [added, setAdded] = useState<FoundInstall[]>([]);
  const [bad, setBad] = useState<BadFolder[]>([]);
  const [chosen, setChosen] = useState<Record<string, Partial<Record<Edition, string>>>>({});

  const installs = [
    ...installsOf(known).map(({ games }): FoundInstall => ({
      store: games[0]?.store ?? "other",
      root: games[0]?.root ?? "",
      editions: games.map((game) => game.edition),
      workshopDir: null,
      prefix: games[0]?.prefix ?? null,
      dataDirs: Object.fromEntries(
        games.flatMap((game) => (game.dataDir ? [[game.edition, game.dataDir]] : [])),
      ),
      missingData: [],
    })),
    ...(detected.data ?? []),
    ...added,
  ]
    .filter(
      (install, index, all) =>
        all.findIndex((other) => samePath(other.root, install.root)) === index,
    )
    .map((install) => {
      const picked = chosen[install.root] ?? {};
      return {
        ...install,
        dataDirs: { ...install.dataDirs, ...picked },
        missingData: install.missingData.filter((edition) => !picked[edition]),
      };
    });

  const chooseData = async (root: string, edition: Edition) => {
    try {
      const folder = await chooseDataFolder(edition);
      if (!folder) return;
      setChosen((current) => ({ ...current, [root]: { ...current[root], [edition]: folder } }));
    } catch (error) {
      showError(error);
    }
  };

  const inspect = async (replacing?: string) => {
    const folder = await files.pickFolder("Choose the XCOM 2 folder");
    if (!folder) return;
    setBad((current) => current.filter((each) => each.path !== replacing && each.path !== folder));
    try {
      const install = await call("inspect_game_folder", { folder });
      setAdded((current) => [...current, install]);
    } catch (error) {
      setBad((current) => [...current, { path: folder, message: errorText(reportOf(error)) }]);
    }
  };

  return {
    searching: detected.isPending,
    installs,
    bad,
    needsData: installs.some((install) => install.missingData.length > 0),
    addFolder: () => inspect(),
    replaceBad: inspect,
    chooseData,
  };
}

const STORES: Store[] = ["steam", "epic", "gog"];

export function FindStep({ finder }: { finder: Finder }) {
  if (finder.searching) {
    return STORES.map((store) => (
      <div key={store} className="flex items-center gap-3.5 rounded-lg border border-line p-4">
        <StoreBadge>{storeName(store)}</StoreBadge>
        <div className="flex grow flex-col gap-2">
          <Skeleton className="h-3 w-[260px]" />
          <Skeleton className="h-2.5 w-40" />
        </div>
        <Spinner size={18} className="text-fg-muted" />
      </div>
    ));
  }

  if (finder.installs.length === 0 && finder.bad.length === 0) {
    return (
      <div className="flex flex-col items-center gap-3 rounded-lg border border-dashed border-line-3 p-9 text-center">
        <FolderOpen size={28} className="text-fg-muted" />
        <span className="text-15 font-semibold text-fg">No XCOM 2 install found</span>
        <p className="m-0 max-w-[420px] text-14 leading-5 text-fg-muted">
          Choose the folder you installed XCOM 2 in. It’s the one that contains the Binaries folder.
        </p>
        <Button variant="primary" icon={FolderPlus} onClick={() => void finder.addFolder()}>
          Add game folder
        </Button>
      </div>
    );
  }

  return (
    <>
      {finder.installs.map((install) => (
        <div
          key={install.root}
          className="flex flex-col gap-2.5 rounded-lg border border-line-2 bg-sidebar p-4"
        >
          <div className="flex items-center gap-3">
            <StoreBadge>{storeName(install.store)}</StoreBadge>
            <Mono className="grow text-13 break-all text-fg">{install.root}</Mono>
          </div>
          <div className="flex gap-4">
            {install.editions
              .toSorted()
              .reverse()
              .map((edition) => (
                <span key={edition} className="flex items-center gap-1.5 text-13 text-fg-2">
                  {install.missingData.includes(edition) ? (
                    <Warning size={14} weight="fill" className="shrink-0 text-warn" />
                  ) : (
                    <Check size={14} className="shrink-0 text-accent" />
                  )}
                  {editionName(edition)}
                </span>
              ))}
          </div>
          {install.missingData.map((edition) => (
            <div key={edition} className="flex items-center gap-3">
              <span className="grow text-13 leading-[18px] text-fg-2">
                Gatecrasher couldn’t find where {editionName(edition)} keeps its mods. Choose its
                xcomgame folder.
              </span>
              <Button
                size="sm"
                icon={FolderOpen}
                onClick={() => void finder.chooseData(install.root, edition)}
              >
                Choose folder
              </Button>
            </div>
          ))}
        </div>
      ))}
      {finder.bad.map((folder) => (
        <div
          key={folder.path}
          className="flex flex-col gap-2.5 rounded-lg border border-danger bg-sidebar p-4"
        >
          <div className="flex items-center gap-3">
            <StoreBadge>Folder</StoreBadge>
            <Mono className="grow text-13 break-all text-fg">{folder.path}</Mono>
            <Button variant="ghost" size="sm" onClick={() => void finder.replaceBad(folder.path)}>
              Choose another folder
            </Button>
          </div>
          <div role="alert" className="flex items-start gap-1.5 text-13 leading-[18px] text-danger">
            <WarningCircle size={14} weight="fill" className="mt-0.5 shrink-0" />
            <span>{folder.message}</span>
          </div>
        </div>
      ))}
      <Button icon={FolderPlus} className="self-start" onClick={() => void finder.addFolder()}>
        Add game folder
      </Button>
    </>
  );
}

// Step 2

export function FoldersStep({ games }: { games: Game[] }) {
  return games.map((game) => <GameFolders key={game.id} game={game} collapsible />);
}

// Step 3

const FILES: Record<WriteMethod, string> = {
  user: "XComModOptions.ini",
  default: "DefaultModOptions.ini",
};

/** The method that works for a game, keeping the one it has when that one works. */
function workingMethod(game: Game, tests: WriteTests): WriteMethod | null {
  const other: WriteMethod = game.writeMethod === "user" ? "default" : "user";
  if (!tests[game.writeMethod].error) return game.writeMethod;
  return tests[other].error ? null : other;
}

export function useWritingTests(games: Game[], enabled: boolean) {
  const { updateGame } = useApp();
  const results = useQueries({
    queries: games.map((game) => ({
      queryKey: ["write-test", game.id],
      enabled,
      staleTime: Infinity,
      queryFn: async () => {
        const tests = await call("test_writing", { gameId: game.id });
        const method = workingMethod(game, tests);
        if (method && method !== game.writeMethod) {
          updateGame(await call("set_write_method", { gameId: game.id, method }));
        }
        return { tests, method };
      },
    })),
  });
  return {
    results,
    done: results.every((result) => !result.isPending),
    working: results.some((result) => result.data?.method),
    retry: () => results.forEach((result) => void result.refetch()),
  };
}

export function WritingStep({
  games,
  tests,
}: {
  games: Game[];
  tests: ReturnType<typeof useWritingTests>;
}) {
  const failures = games.flatMap((game, index) => {
    const result = tests.results[index];
    if (!result || result.isFetching || (!result.isError && result.data?.method)) return [];
    const report = result.isError
      ? reportOf(result.error)
      : (result.data?.tests.user.error ?? result.data?.tests.default.error);
    return [{ game, why: report ? errorText(report) : "", retry: () => void result.refetch() }];
  });

  return (
    <>
      <Panel className="flex flex-col px-4 py-1">
        {games.map((game, index) => {
          const result = tests.results[index];
          const method = result?.data?.method;
          return (
            <div
              key={game.id}
              className="flex min-h-12 items-center gap-3 border-b border-line last:border-b-0"
            >
              <StoreBadge>{storeName(game.store)}</StoreBadge>
              <span className="grow text-14 text-fg">{editionName(game.edition)}</span>
              {!result || result.isFetching ? (
                <span className="flex items-center gap-2 text-14 text-fg-2" role="status">
                  <Spinner />
                  Testing
                </span>
              ) : method ? (
                <span className="flex items-center gap-2 text-14 text-fg-2">
                  <CheckCircle size={18} className="shrink-0 text-accent" />
                  <span>
                    Wrote and read back <Mono className="text-13 text-fg">{FILES[method]}</Mono>
                  </span>
                </span>
              ) : (
                <span className="flex items-center gap-2 text-14 text-danger">
                  <WarningCircle size={18} weight="fill" className="shrink-0" />
                  Couldn’t write
                </span>
              )}
            </div>
          );
        })}
      </Panel>
      {failures.map(({ game, why, retry }) => (
        <ErrorBlock
          key={game.id}
          actions={
            <Button size="sm" onClick={retry}>
              Test again
            </Button>
          }
        >
          {editionName(game.edition)} on {storeName(game.store)}: couldn’t write {FILES.user} or{" "}
          {FILES.default}. {why}
        </ErrorBlock>
      ))}
    </>
  );
}

// Step 4

function useLibraries(games: Game[], enabled: boolean) {
  return useQueries({
    queries: games.map((game) => ({
      queryKey: ["library", game.id],
      queryFn: () => call("library", { gameId: game.id, rescan: true }),
      enabled,
      staleTime: Infinity,
    })),
  });
}

export function ModsStep({ games }: { games: Game[] }) {
  const libraries = useLibraries(games, true);
  return (
    <>
      <Panel className="flex flex-col px-4 py-1">
        {games.map((game, index) => {
          const library = libraries[index];
          return (
            <div
              key={game.id}
              className="flex min-h-12 items-center gap-3 border-b border-line last:border-b-0"
            >
              <StoreBadge>{storeName(game.store)}</StoreBadge>
              <span className="grow text-14 text-fg">{editionName(game.edition)}</span>
              {library?.data ? (
                <span className="text-14 text-fg-2">
                  {plural(library.data.mods.length, "mod")},{" "}
                  {library.data.mods.filter((mod) => mod.enabled).length} on
                </span>
              ) : library?.isError ? (
                <span className="text-13 text-danger">{errorText(reportOf(library.error))}</span>
              ) : (
                <Spinner />
              )}
            </div>
          );
        })}
      </Panel>
      <div className="flex items-center gap-2 text-14 text-fg-2">
        <UsersThree size={16} className="shrink-0 text-accent" />
        Each game’s current set is saved as the profile “Default”.
      </div>
    </>
  );
}

// Step 5

type Job =
  | { state: "idle" }
  | { state: "downloading"; id: number; percent: number; name: string }
  | { state: "installing"; name: string }
  | { state: "done" }
  | { state: "failed"; message: string };

function HighlanderCard({
  game,
  installed,
  needing,
  onBusy,
}: {
  game: Game;
  installed: boolean;
  needing: number;
  onBusy: (busy: boolean) => void;
}) {
  const dlcName = highlanderOf(game.edition);
  const name = nameOf(dlcName);
  const [job, setJob] = useState<Job>({ state: "idle" });
  const jobId = job.state === "downloading" ? job.id : null;
  const part = job.state === "downloading" ? job.name : name;

  const fail = useCallback(
    (error: unknown) => {
      setJob({ state: "failed", message: errorText(reportOf(error)) });
      onBusy(false);
    },
    [onBusy],
  );

  const download = useCallback(
    (dlcName: string) =>
      call("download_core_mod", { dlcName })
        .then((id) => setJob({ state: "downloading", id, percent: 0, name: nameOf(dlcName) }))
        .catch(fail),
    [fail],
  );

  useEffect(() => {
    if (jobId === null) return;
    /** Installs a download, then fetches the Alien Hunters part when the game turns out to need it. */
    const install = async (path: string, version: string) => {
      setJob({ state: "installing", name: part });
      const plan = await call("inspect_install", { gameId: game.id, source: path });
      const { library } = await call("install", {
        gameId: game.id,
        request: {
          token: plan.token,
          mods: plan.mods.map((mod) => ({ dlcName: mod.dlcName, replace: true, gameId: null })),
          turnOn: true,
          keepArchive: true,
          source: "gitHub",
          version,
        },
      });
      const missing = library.findings
        .find((each) => each.check === "alienHunters")
        ?.fixes.find((fix) => fix.kind === "installCore");
      if (missing) return download(missing.dlcName);
      setJob({ state: "done" });
      onBusy(false);
    };
    const stop = listen((event) => {
      if (event.type !== "download" || event.id !== jobId) return;
      const { state } = event;
      if (state.status === "running") {
        const percent = event.total ? Math.round((event.received / event.total) * 100) : 0;
        setJob({ state: "downloading", id: jobId, percent, name: part });
      } else if (state.status === "done") {
        install(state.path, state.version).catch(fail);
      } else {
        setJob(
          state.status === "failed"
            ? { state: "failed", message: state.message }
            : { state: "idle" },
        );
        onBusy(false);
      }
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [download, fail, game.id, jobId, onBusy, part]);

  const start = () => {
    onBusy(true);
    void download(dlcName);
  };

  const where = `${editionName(game.edition)} on ${storeName(game.store)}`;
  return (
    <Panel className="flex flex-col gap-3 px-4 py-3.5">
      <div className="flex items-center gap-3.5">
        <ModArt />
        {job.state === "downloading" || job.state === "installing" ? (
          <div className="flex grow flex-col gap-2" role="status">
            <span className="text-15 font-semibold text-fg">
              {job.state === "installing" ? `Installing ${job.name}` : `Downloading ${job.name}`}
            </span>
            {job.state === "downloading" && (
              <div className="flex items-center gap-2.5">
                <Progress value={job.percent} label={`Downloading ${job.name}`} className="w-80" />
                <span className="text-13 text-fg-muted tabular-nums">{job.percent}%</span>
              </div>
            )}
          </div>
        ) : (
          <div className="flex grow flex-col gap-1">
            <span className="text-15 font-semibold text-fg">
              {job.state === "done"
                ? `${name} is installed and on`
                : installed
                  ? `${name} is installed`
                  : needing > 0
                    ? `${needing} of your mods need${needing === 1 ? "s" : ""} the ${name}`
                    : `Most mods need the ${name}`}
            </span>
            <span className="text-13 text-fg-muted">{where}</span>
          </div>
        )}
        {job.state === "downloading" && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => call("cancel_download", { id: job.id }).catch(showError)}
          >
            Cancel
          </Button>
        )}
        {!installed && (job.state === "idle" || job.state === "failed") && (
          <Button icon={DownloadSimple} onClick={start}>
            Install from GitHub
          </Button>
        )}
        {(installed || job.state === "done") && (
          <CheckCircle size={20} className="shrink-0 text-accent" />
        )}
      </div>
      {job.state === "failed" && <ErrorBlock>{job.message}</ErrorBlock>}
    </Panel>
  );
}

export function HighlanderStep({
  games,
  onBusy,
}: {
  games: Game[];
  onBusy: (busy: boolean) => void;
}) {
  const libraries = useLibraries(games, true);
  if (libraries.some((library) => library.isPending)) {
    return (
      <Panel className="flex items-center gap-2.5 px-4 py-3.5 text-14 text-fg-2" role="status">
        <Spinner />
        Checking what your mods need
      </Panel>
    );
  }

  return games.map((game, index) => {
    const library = libraries[index]?.data;
    const highlander = highlanderOf(game.edition).toLowerCase();
    return (
      <HighlanderCard
        key={game.id}
        game={game}
        installed={library?.mods.some((mod) => mod.dlcName.toLowerCase() === highlander) ?? false}
        needing={library?.findings.find((each) => each.check === "highlander")?.mods.length ?? 0}
        onBusy={onBusy}
      />
    );
  });
}

export const describeFound = (finder: Finder) =>
  finder.searching
    ? "Looking in Steam, Epic and GOG."
    : finder.installs.length === 0
      ? "Looked in Steam, Epic and GOG."
      : `Found ${plural(finder.installs.length, "install")}. Gatecrasher sets up each one.`;
