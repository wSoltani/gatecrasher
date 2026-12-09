import {
  ArrowSquareOut,
  CaretDown,
  FileZip,
  FolderOpen,
  Funnel,
  Link as LinkIcon,
  Plus,
} from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useNavigate } from "react-router";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { useUi } from "@/app/store";
import { Page } from "@/components/shell/Page";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { DropArea, EmptyState, ErrorBlock, Skeleton, Spinner } from "@/components/ui/surfaces";
import { PageHead } from "@/components/ui/text";
import { guarded, UnsavedDialog } from "@/features/config/guard";
import { ARCHIVE_EXTENSIONS } from "@/features/install/InstallDialog";
import { errorText, rowProblem } from "@/lib/copy";
import { editionName } from "@/lib/format";
import { files, reportOf } from "@/lib/ipc";
import { NEXUS_URL, openUrl } from "@/lib/links";
import type { Library, Mod } from "@/lib/types";

import { useModActions } from "./actions";
import { BulkBar } from "./BulkBar";
import { DetailsPanel, type DetailsTab } from "./DetailsPanel";
import { applyFilters, describeFilters, isFiltering, sortMods, useModsView } from "./filters";
import { ModRow, type RowHandlers } from "./ModRow";
import { Toolbar } from "./Toolbar";

const ROW_HEIGHT = 64;
const ROW_GAP = 2;

function useAddMods() {
  const navigate = useNavigate();
  const { openInstall } = useUi.getState();
  return {
    fromFile: async () => {
      const path = await files.pick({
        title: "Choose a mod archive",
        extensions: ARCHIVE_EXTENSIONS,
      });
      if (path) openInstall({ path, origin: "manual" });
    },
    fromFolder: async () => {
      const path = await files.pickFolder("Choose a mod folder");
      if (path) openInstall({ path, origin: "manual" });
    },
    workshop: () => void navigate("/get/workshop"),
    nexus: () => {
      openUrl(NEXUS_URL).catch(showError);
      void navigate("/get/nexus");
    },
  };
}

function AddModsMenu({ disabled }: { disabled: boolean }) {
  const add = useAddMods();
  return (
    <Menu
      width={230}
      align="end"
      trigger={
        <Button
          icon={Plus}
          trailingIcon={CaretDown}
          disabled={disabled}
          className="data-[popup-open]:border-accent"
        >
          Add mods
        </Button>
      }
    >
      <MenuItem icon={FileZip} onClick={() => void add.fromFile()}>
        Install from file
      </MenuItem>
      <MenuItem icon={FolderOpen} onClick={() => void add.fromFolder()}>
        Install from folder
      </MenuItem>
      <MenuSeparator />
      <MenuItem icon={LinkIcon} onClick={add.workshop}>
        Workshop link
      </MenuItem>
      <MenuItem icon={ArrowSquareOut} onClick={add.nexus}>
        Browse on Nexus
      </MenuItem>
    </Menu>
  );
}

function LoadingList() {
  return (
    <>
      <div className="flex items-center gap-2 text-14 text-fg-2" role="status">
        <Spinner />
        Reading mod folders
      </div>
      <div className="flex flex-col gap-0.5 overflow-hidden" aria-hidden>
        {Array.from({ length: 9 }, (_, index) => (
          <div key={index} className="flex h-16 shrink-0 items-center gap-3.5 px-3">
            <Skeleton className="h-[50px] w-[84px]" />
            <div className="flex grow flex-col gap-2">
              <Skeleton className="h-3" style={{ width: `${32 + ((index * 7) % 24)}%` }} />
              <Skeleton className="h-2.5" style={{ width: `${18 + ((index * 5) % 14)}%` }} />
            </div>
            <Skeleton className="h-[22px] w-[72px]" />
            <Skeleton className="h-5 w-9 rounded-full" />
          </div>
        ))}
      </div>
    </>
  );
}

function NoMods() {
  const game = useGame();
  const add = useAddMods();
  return (
    <div className="flex grow flex-col items-center justify-center gap-4 pb-5">
      <div className="flex flex-col items-center gap-1.5 text-center">
        <h2 className="m-0 font-display text-24 leading-7 font-bold text-fg">
          No mods for {editionName(game.edition)} yet
        </h2>
        <p className="m-0 text-14 leading-5 text-fg-muted">
          Install a mod from a file you downloaded, or get one from the Workshop or Nexus.
        </p>
      </div>
      <DropArea
        className="w-[560px]"
        title="Drop a mod archive or folder here"
        description=".zip, .7z, .rar or a folder with a .XComMod file"
      >
        <Button icon={FileZip} onClick={() => void add.fromFile()}>
          Choose file
        </Button>
        <Button icon={FolderOpen} onClick={() => void add.fromFolder()}>
          Choose folder
        </Button>
      </DropArea>
      <div className="flex gap-2">
        <Button variant="ghost" icon={LinkIcon} onClick={add.workshop}>
          Get Workshop mods
        </Button>
        <Button variant="ghost" icon={ArrowSquareOut} onClick={add.nexus}>
          Browse on Nexus
        </Button>
      </div>
    </div>
  );
}

function ModList({ library, paused }: { library: Library; paused: boolean }) {
  const { filters, sort, checked, setChecked, clearFilters } = useModsView();
  const selected = useUi((state) => state.selectedMod);
  const revealMod = useUi((state) => state.revealMod);
  const actions = useLibraryActions();
  const modActions = useModActions();
  const [tab, setTab] = useState<DetailsTab>("overview");
  const scroller = useRef<HTMLDivElement>(null);

  const problems = useMemo(() => {
    const byMod = new Map<string, string>();
    for (const finding of library.findings) {
      if (finding.ignored) continue;
      for (const ref of finding.mods) {
        const mod = library.mods.find((each) => each.key === ref.key);
        if (mod && !byMod.has(ref.key)) byMod.set(ref.key, rowProblem(finding, mod));
      }
    }
    return byMod;
  }, [library]);

  const visible = useMemo(
    () => sortMods(applyFilters(library.mods, filters, new Set(problems.keys())), sort),
    [filters, library.mods, problems, sort],
  );
  const current = library.mods.find((mod) => mod.key === selected) ?? visible[0] ?? null;
  const ticked = useMemo(
    () => library.mods.filter((mod) => checked.has(mod.key)),
    [checked, library.mods],
  );

  const virtual = useVirtualizer({
    count: visible.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT + ROW_GAP,
    overscan: 10,
  });

  useEffect(() => {
    if (!revealMod) return;
    if (isFiltering(filters)) return clearFilters();
    const index = visible.findIndex((mod) => mod.key === revealMod);
    if (index >= 0) virtual.scrollToIndex(index, { align: "center" });
    useUi.getState().reveal(null);
  }, [clearFilters, filters, revealMod, virtual, visible]);

  const latest = useRef({ visible, current, checked });
  useEffect(() => {
    latest.current = { visible, current, checked };
  });

  const handlers = useMemo<RowHandlers>(() => {
    const check = (keys: string[], on: boolean) => {
      const next = new Set(latest.current.checked);
      for (const key of keys) {
        if (on) next.add(key);
        else next.delete(key);
      }
      setChecked(next);
    };
    return {
      onOpen: (mod: Mod, event: MouseEvent | KeyboardEvent) => {
        const { visible, current, checked } = latest.current;
        if (event.ctrlKey || event.metaKey) return check([mod.key], !checked.has(mod.key));
        if (event.shiftKey && current) {
          const from = visible.findIndex((each) => each.key === current.key);
          const to = visible.findIndex((each) => each.key === mod.key);
          const range = visible.slice(Math.min(from, to), Math.max(from, to) + 1);
          return check(
            range.map((each) => each.key),
            true,
          );
        }
        guarded(() => useUi.getState().selectMod(mod.key));
      },
      onCheck: (mod, on) => check([mod.key], on),
      onToggle: (mod, enabled) => void actions.setEnabled([mod.key], enabled),
      onOpenFolder: (mod) => void modActions.openFolder(mod),
      onOpenWorkshop: modActions.openWorkshop,
      onReinstall: (mod) => void modActions.reinstall(mod),
      onEditConfig: (mod) =>
        guarded(() => {
          useUi.getState().selectMod(mod.key);
          setTab("config");
        }),
      onRemove: (mod) => void modActions.removeMods([mod]),
    };
  }, [actions, modActions, setChecked]);

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (!step || !(event.target as HTMLElement).matches("[role=row]")) return;
      event.preventDefault();
      const { visible, current } = latest.current;
      const index = Math.max(
        0,
        visible.findIndex((mod) => mod.key === current?.key),
      );
      const next = Math.min(visible.length - 1, Math.max(0, index + step));
      const target = visible[next];
      if (!target) return;
      guarded(() => {
        useUi.getState().selectMod(target.key);
        virtual.scrollToIndex(next);
        requestAnimationFrame(() =>
          scroller.current
            ?.querySelector<HTMLElement>(`[data-index="${next}"] [role=row]`)
            ?.focus(),
        );
      });
    },
    [virtual],
  );

  return (
    <>
      <Page className="gap-3.5 pb-0">
        <PageHead title="Mods">
          <AddModsMenu disabled={paused} />
        </PageHead>
        <Toolbar mods={library.mods} problems={problems.size} onRescan={actions.rescan} />
        {ticked.length > 0 && (
          <BulkBar mods={ticked} paused={paused} onClear={() => setChecked(new Set())} />
        )}
        {visible.length === 0 ? (
          <EmptyState
            icon={Funnel}
            title="No mods match these filters"
            description={describeFilters(filters)}
          >
            <Button onClick={clearFilters}>Clear filters</Button>
          </EmptyState>
        ) : (
          <div
            ref={scroller}
            role="grid"
            aria-label="Mods"
            aria-rowcount={visible.length}
            onKeyDown={onKeyDown}
            className="-mx-5 min-h-0 grow overflow-y-auto px-5 pb-5"
          >
            <div className="relative" style={{ height: virtual.getTotalSize() - ROW_GAP }}>
              {virtual.getVirtualItems().map((item) => {
                const mod = visible[item.index];
                if (!mod) return null;
                return (
                  <div
                    key={mod.key}
                    data-index={item.index}
                    role="rowgroup"
                    className="absolute top-0 left-0 w-full"
                    style={{ transform: `translateY(${item.start}px)` }}
                  >
                    <ModRow
                      mod={mod}
                      problem={problems.get(mod.key) ?? null}
                      selected={mod.key === current?.key}
                      checked={checked.size > 0 ? checked.has(mod.key) : null}
                      paused={paused}
                      {...handlers}
                    />
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </Page>
      {current && (
        <DetailsPanel
          mod={current}
          library={library}
          tab={tab}
          onTabChange={setTab}
          paused={paused}
        />
      )}
      <UnsavedDialog />
    </>
  );
}

export function ModsScreen() {
  const library = useLibrary();
  const paused = useUi((state) => state.play === "running");

  if (library.data && library.data.mods.length > 0)
    return <ModList library={library.data} paused={paused} />;

  return (
    <Page className="gap-3.5">
      <PageHead title="Mods">
        <AddModsMenu disabled={paused || !library.data} />
      </PageHead>
      {library.isError ? (
        <ErrorBlock
          actions={
            <Button size="sm" onClick={() => void library.refetch()}>
              Try again
            </Button>
          }
        >
          {errorText(reportOf(library.error))}
        </ErrorBlock>
      ) : library.data ? (
        <NoMods />
      ) : (
        <LoadingList />
      )}
    </Page>
  );
}
