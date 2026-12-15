import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CaretDown, CaretUp, CheckCircle, FolderPlus, Plus, Warning } from "@phosphor-icons/react";
import { type ReactNode, useState } from "react";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { StoreBadge } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { ErrorBlock, Panel, Skeleton } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { errorText } from "@/lib/copy";
import { editionName, plural, storeName } from "@/lib/format";
import { call, files, reportOf } from "@/lib/ipc";
import type { Folders, Game, RootKind } from "@/lib/types";
import { isMac } from "@/lib/platform";

export const foldersKey = (gameId: number) => ["folders", gameId] as const;

export function useFolders(game: Game) {
  return useQuery({
    queryKey: foldersKey(game.id),
    queryFn: () => call("game_folders", { gameId: game.id }),
  });
}

/** How many of a game's folders are missing on disk. */
export function missingFolders(folders: Folders): number {
  return (
    Number(!folders.exeFound) +
    Number(folders.dataDir !== null && !folders.dataDirFound) +
    Number(!folders.configDirExists) +
    folders.modRoots.filter((root) => !root.exists).length
  );
}

const ROOT_LABELS: Record<RootKind, string> = {
  default: "Mod folder",
  workshop: "Workshop folder",
  custom: "Extra mod folder",
};

function Missing({ children = "Missing" }: { children?: string }) {
  return (
    <span className="flex items-center gap-1.5 text-13 text-fg-2">
      <Warning size={14} weight="fill" className="shrink-0 text-warn" />
      {children}
    </span>
  );
}

function FolderRow({
  label,
  path,
  note,
  children,
}: {
  label: string;
  path: string;
  note?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="grid min-h-12 grid-cols-[140px_minmax(0,1fr)_auto] items-center gap-3 border-b border-line py-1.5 last:border-b-0">
      <span className="text-13 text-fg-faint">{label}</span>
      <div className="flex min-w-0 flex-col gap-[3px]">
        <Mono className="break-all">{path}</Mono>
        {note}
      </div>
      <div className="flex gap-1.5">{children}</div>
    </div>
  );
}

interface GameFoldersProps {
  game: Game;
  /** Starts folded to one line when every folder is there. */
  collapsible?: boolean;
  actions?: ReactNode;
}

/** A game's folders, with a way to fix each one that is missing or wrong. */
export function GameFolders({ game, collapsible = false, actions }: GameFoldersProps) {
  const { updateGame } = useApp();
  const client = useQueryClient();
  const folders = useFolders(game);
  const [shown, setShown] = useState(false);

  const changed = (next?: Game) => {
    if (next) updateGame(next);
    void client.invalidateQueries({ queryKey: foldersKey(game.id) });
    void client.invalidateQueries({ queryKey: ["library", game.id] });
    void client.invalidateQueries({ queryKey: ["mod-counts"] });
  };

  const run = (work: () => Promise<Game | null>) =>
    work()
      .then((next) => changed(next ?? undefined))
      .catch(showError);

  const pickThen = async (title: string, work: (folder: string) => Promise<Game | null>) => {
    const folder = await files.pickFolder(title);
    if (folder) await run(() => work(folder));
  };

  const header = (trailing?: ReactNode) => (
    <div className="flex min-h-8 items-center gap-2.5">
      <StoreBadge>{storeName(game.store)}</StoreBadge>
      <span className="grow text-14 font-semibold text-fg">{editionName(game.edition)}</span>
      {trailing}
    </div>
  );

  if (folders.isError) {
    return (
      <Panel className="flex flex-col gap-3 px-4 py-3.5">
        {header()}
        <ErrorBlock>{errorText(reportOf(folders.error))}</ErrorBlock>
      </Panel>
    );
  }
  if (!folders.data) {
    return (
      <Panel className="flex flex-col gap-3 px-4 py-3.5">
        {header()}
        <Skeleton className="h-3 w-3/4" />
        <Skeleton className="h-3 w-2/3" />
      </Panel>
    );
  }

  const data = folders.data;
  const total = 2 + Number(data.dataDir !== null) + data.modRoots.length;
  const complete = missingFolders(data) === 0;
  const folded = collapsible && complete && !shown;

  return (
    <Panel className="flex flex-col gap-1 px-4 py-3.5">
      {header(
        <>
          {collapsible && complete && (
            <>
              <span className="flex items-center gap-1.5 text-13 text-fg-2">
                <CheckCircle size={16} className="shrink-0 text-accent" />
                All {plural(total, "folder")} found
              </span>
              <Button
                variant="ghost"
                size="sm"
                trailingIcon={shown ? CaretUp : CaretDown}
                onClick={() => setShown(!shown)}
              >
                {shown ? "Hide" : "Show"}
              </Button>
            </>
          )}
          {actions}
        </>,
      )}
      {!folded && (
        <div className="flex flex-col">
          <FolderRow
            label="Game folder"
            path={data.gameDir}
            note={
              !data.exeFound && (
                <Missing>{isMac ? "The XCOM 2 app isn’t in it" : "XCom2.exe isn’t in it"}</Missing>
              )
            }
          />
          {data.dataDir !== null && (
            <FolderRow
              label="Game data folder"
              path={data.dataDir}
              note={!data.dataDirFound && <Missing>The xcomgame folder isn’t in it</Missing>}
            >
              <Button
                variant="ghost"
                size="sm"
                onClick={() =>
                  void pickThen(
                    `Choose the xcomgame folder of ${editionName(game.edition)}`,
                    (folder) => call("set_data_dir", { gameId: game.id, folder }),
                  )
                }
              >
                Change
              </Button>
            </FolderRow>
          )}
          {data.modRoots.map((root) => (
            <FolderRow
              key={root.path}
              label={ROOT_LABELS[root.kind]}
              path={root.path}
              note={!root.exists && <Missing />}
            >
              {!root.exists && root.kind !== "workshop" && (
                <Button
                  size="sm"
                  icon={FolderPlus}
                  onClick={() =>
                    void run(() => call("create_mod_root", { gameId: game.id, folder: root.path }))
                  }
                >
                  Create folder
                </Button>
              )}
              {root.kind === "custom" && (
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() =>
                    void run(() => call("remove_mod_root", { gameId: game.id, folder: root.path }))
                  }
                >
                  Stop using
                </Button>
              )}
            </FolderRow>
          ))}
          <FolderRow
            label="Config folder"
            path={data.configDir}
            note={
              !data.configDirExists && (
                <Missing>Missing. The game creates it the first time it starts.</Missing>
              )
            }
          >
            <Button
              variant="ghost"
              size="sm"
              onClick={() =>
                void pickThen("Choose the config folder", (folder) =>
                  call("set_config_dir", { gameId: game.id, folder }),
                )
              }
            >
              Change
            </Button>
          </FolderRow>
          <Button
            variant="ghost"
            size="sm"
            icon={Plus}
            className="mt-1.5 -ml-3 self-start"
            onClick={() =>
              void pickThen("Choose a folder with mods in it", (folder) =>
                call("add_mod_root", { gameId: game.id, folder }),
              )
            }
          >
            Add mod folder
          </Button>
        </div>
      )}
    </Panel>
  );
}
