import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowCounterClockwise, ArrowSquareOut, DotsThree } from "@phosphor-icons/react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { useGame } from "@/app/context";
import { showError } from "@/app/library";
import { useUi } from "@/app/store";
import { Button, IconButton } from "@/components/ui/button";
import { Select } from "@/components/ui/field";
import { Menu, MenuItem } from "@/components/ui/menu";
import { Segmented } from "@/components/ui/segmented";
import { ErrorBlock, Skeleton } from "@/components/ui/surfaces";
import { Tabs } from "@/components/ui/tabs";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { plural } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { ConfigFile, ErrorReport, Mod } from "@/lib/types";

import { guarded, setUnsaved } from "./guard";
import { diffLines, splitLines } from "./model";
import { type Edits, SettingsView } from "./SettingsView";
import { TextView } from "./TextView";

type View = "settings" | "text";

const VIEWS = [
  { value: "settings", label: "Settings" },
  { value: "text", label: "Text" },
] as const;

const MAX_FILE_TABS = 2;

/** A config file's path inside the mod, without the folder every one of them shares. */
const shortName = (file: string) => file.replace(/^Config\//i, "");

interface FileEditorProps {
  mod: Mod;
  file: string;
  config: ConfigFile;
  onSaved: (config: ConfigFile) => void;
}

function FileEditor({ mod, file, config, onSaved }: FileEditorProps) {
  const game = useGame();
  const running = useUi((state) => state.play === "running");
  const [view, setView] = useState<View>("settings");
  const [text, setText] = useState(config.text);
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState<ErrorReport | null>(null);

  const name = shortName(file);

  const { lines, eol } = useMemo(() => splitLines(text), [text]);
  const saved = useMemo(() => splitLines(config.text).lines, [config.text]);
  const diff = useMemo(() => diffLines(saved, lines), [saved, lines]);

  const edits = useMemo<Edits>(() => {
    const write = (change: (lines: string[]) => string[]) =>
      setText((current) => {
        const parts = splitLines(current);
        return change(parts.lines).join(parts.eol);
      });
    return {
      setLine: (line, raw) => write((all) => all.map((old, index) => (index === line ? raw : old))),
      removeLine: (line) => write((all) => all.filter((_, index) => index !== line)),
      insertAfter: (line, raw) =>
        write((all) => [...all.slice(0, line + 1), raw, ...all.slice(line + 1)]),
    };
  }, []);

  const save = useCallback(async () => {
    setSaving(true);
    setFailure(null);
    try {
      onSaved(
        await call("write_config", { gameId: game.id, key: mod.key, file, text: lines.join(eol) }),
      );
      toast(`Saved ${name}`);
      return true;
    } catch (error) {
      setFailure(reportOf(error));
      setSaving(false);
      return false;
    }
  }, [eol, file, game.id, lines, mod.key, name, onSaved]);

  useEffect(() => {
    setUnsaved(diff.count > 0 ? { file: name, title: mod.title, changes: diff.count, save } : null);
    return () => setUnsaved(null);
  }, [diff.count, mod.title, name, save]);

  const restore = async () => {
    try {
      onSaved(await call("restore_config", { gameId: game.id, key: mod.key, file }));
      toast(`Restored ${name} to the mod’s original`);
    } catch (error) {
      showError(error);
    }
  };

  const path = `${mod.folder}\\${file.replaceAll("/", "\\")}`;
  return (
    <>
      <div className="flex shrink-0 items-center justify-between">
        <Segmented label="View" value={view} onValueChange={setView} options={VIEWS} />
        <Menu
          width={240}
          align="end"
          trigger={<IconButton icon={DotsThree} label={`More for ${name}`} />}
        >
          <MenuItem
            icon={ArrowSquareOut}
            onClick={() => call("open_path", { path }).catch(showError)}
          >
            Open in your editor
          </MenuItem>
          <MenuItem
            icon={ArrowCounterClockwise}
            disabled={!config.canRestore || running}
            onClick={() => guarded(() => void restore())}
          >
            Restore the mod’s original
          </MenuItem>
        </Menu>
      </div>
      {view === "settings" ? (
        <SettingsView
          lines={lines}
          changed={diff.changed}
          edits={edits}
          onEditAsText={() => setView("text")}
        />
      ) : (
        <TextView label={name} text={text} lines={lines} onChange={setText} />
      )}
      {failure && <ErrorBlock>{errorText(failure)}</ErrorBlock>}
      <div className="flex shrink-0 items-center gap-2 border-t border-line pt-3">
        <span
          className={`grow text-13 ${diff.count > 0 ? "text-warn-fg" : "text-fg-faint"}`}
          role="status"
        >
          {diff.count > 0 ? `${plural(diff.count, "unsaved change")}` : "No changes"}
        </span>
        <Button
          size="sm"
          disabled={diff.count === 0 || saving}
          onClick={() => setText(config.text)}
        >
          Revert
        </Button>
        <Button
          variant="primary"
          size="sm"
          disabled={diff.count === 0 || saving || running}
          onClick={() => void save()}
        >
          Save
        </Button>
      </div>
    </>
  );
}

/** Edits a mod's config files, one at a time. */
export function ConfigEditor({ mod }: { mod: Mod }) {
  const game = useGame();
  const client = useQueryClient();
  const [picked, setPicked] = useState(mod.configFiles[0] ?? "");
  const file = mod.configFiles.includes(picked) ? picked : (mod.configFiles[0] ?? "");
  const queryKey = ["config", game.id, mod.key, file];

  const config = useQuery({
    queryKey,
    queryFn: () => call("read_config", { gameId: game.id, key: mod.key, file }),
    enabled: file !== "",
    staleTime: Infinity,
    gcTime: 0,
  });

  if (!file) return <p className="m-0 text-14 text-fg-muted">This mod has no config files.</p>;

  const options = mod.configFiles.map((each) => ({ value: each, label: shortName(each) }));
  const pick = (next: string) => guarded(() => setPicked(next));

  return (
    <div className="flex min-h-0 grow flex-col gap-3">
      {mod.configFiles.length > MAX_FILE_TABS ? (
        <Select
          label="Config file"
          className="w-full shrink-0 font-mono"
          value={file}
          onValueChange={pick}
          options={options}
        />
      ) : (
        mod.configFiles.length > 1 && (
          <Tabs
            value={file}
            onValueChange={pick}
            items={options}
            className="shrink-0"
            listClassName="gap-4"
          />
        )
      )}
      {config.isError ? (
        <ErrorBlock
          actions={
            <Button size="sm" onClick={() => void config.refetch()}>
              Try again
            </Button>
          }
        >
          {errorText(reportOf(config.error))}
        </ErrorBlock>
      ) : config.data ? (
        <FileEditor
          key={`${file}:${config.dataUpdatedAt}`}
          mod={mod}
          file={file}
          config={config.data}
          onSaved={(next) => client.setQueryData(queryKey, next)}
        />
      ) : (
        <div className="flex flex-col gap-3" role="status" aria-label="Reading the file">
          <Skeleton className="h-[30px] w-32" />
          {[70, 55, 80, 60].map((width) => (
            <Skeleton key={width} className="h-3.5" style={{ width: `${width}%` }} />
          ))}
        </div>
      )}
    </div>
  );
}
