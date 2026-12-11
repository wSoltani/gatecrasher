import {
  ArrowCounterClockwise,
  ArrowSquareOut,
  ArrowsClockwise,
  Flag,
  FolderOpen,
  PencilSimple,
  Trash,
} from "@phosphor-icons/react";
import { type ReactNode, useState } from "react";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { Tag } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { Divider } from "@/components/ui/surfaces";
import { KeyValues, Mono, Text } from "@/components/ui/text";
import { bytes, date, fileName } from "@/lib/format";
import { call } from "@/lib/ipc";
import type { Mod } from "@/lib/types";

import { isSubscription, useModActions } from "../actions";

type Row = readonly [string, ReactNode];

const optional = (label: string, value: ReactNode): Row[] => (value ? [[label, value]] : []);

function useModPatch(mod: Mod) {
  const { data: library } = useLibrary();
  const { show } = useLibraryActions();
  return (patch: Partial<Mod>) => {
    if (!library) return;
    show({
      ...library,
      mods: library.mods.map((each) => (each.key === mod.key ? { ...each, ...patch } : each)),
    });
  };
}

function Tags({ mod }: { mod: Mod }) {
  const game = useGame();
  const patch = useModPatch(mod);
  const [draft, setDraft] = useState<string | null>(null);

  const save = async () => {
    if (draft === null) return;
    const tags = [
      ...new Set(
        draft
          .split(",")
          .map((tag) => tag.trim())
          .filter(Boolean),
      ),
    ];
    setDraft(null);
    try {
      await call("set_mod_tags", { gameId: game.id, dlcName: mod.dlcName, tags });
      patch({ userTags: tags });
    } catch (error) {
      showError(error);
    }
  };

  if (draft !== null) {
    return (
      <input
        autoFocus
        aria-label="Your tags, separated by commas"
        placeholder="Your tags, separated by commas"
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => void save()}
        onKeyDown={(event) => {
          if (event.key === "Enter") void save();
          if (event.key === "Escape") setDraft(null);
        }}
        className="h-7 w-full rounded-md border border-line-2 bg-field px-2 text-13 text-fg outline-offset-0 placeholder:text-fg-faint"
      />
    );
  }

  return (
    <span className="flex flex-wrap items-center gap-1.5">
      {mod.tags.map((tag) => (
        <Tag key={`mod:${tag}`}>{tag}</Tag>
      ))}
      {mod.userTags.map((tag) => (
        <Tag key={`user:${tag}`} tone="accent">
          {tag}
        </Tag>
      ))}
      <IconButton
        icon={PencilSimple}
        label="Edit your tags"
        size={24}
        iconSize={14}
        onClick={() => setDraft(mod.userTags.join(", "))}
      />
    </span>
  );
}

function Description({ mod }: { mod: Mod }) {
  const game = useGame();
  const patch = useModPatch(mod);
  const [draft, setDraft] = useState<string | null>(null);
  const shown = mod.userDescription ?? mod.description;

  const save = async (text: string | null) => {
    setDraft(null);
    const mine = text?.trim() || null;
    const description = mine === mod.description.trim() ? null : mine;
    if (description === mod.userDescription) return;
    try {
      await call("set_mod_description", { gameId: game.id, dlcName: mod.dlcName, description });
      patch({ userDescription: description });
    } catch (error) {
      showError(error);
    }
  };

  if (draft !== null) {
    return (
      <textarea
        autoFocus
        aria-label="Description"
        placeholder="Your description of this mod"
        rows={6}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onFocus={(event) => event.target.select()}
        onBlur={() => void save(draft)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) void save(draft);
          if (event.key === "Escape") setDraft(null);
        }}
        className="w-full resize-none rounded-md border border-line-2 bg-field px-2 py-1.5 text-14 leading-5 text-fg outline-offset-0 placeholder:text-fg-faint"
      />
    );
  }

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-start gap-2">
        <Text
          tone={shown ? "secondary" : "faint"}
          className="line-clamp-6 min-w-0 flex-1 whitespace-pre-line"
        >
          {shown || "No description"}
        </Text>
        <IconButton
          icon={PencilSimple}
          label="Edit description"
          size={24}
          iconSize={14}
          className="-mt-0.5"
          onClick={() => setDraft(shown)}
        />
      </div>
      {mod.userDescription !== null && (
        <Button
          variant="link"
          size="sm"
          icon={ArrowCounterClockwise}
          className="-ml-1.5 self-start"
          onClick={() => void save(null)}
        >
          Use the mod’s description
        </Button>
      )}
    </div>
  );
}

export function Overview({ mod, paused }: { mod: Mod; paused: boolean }) {
  const game = useGame();
  const patch = useModPatch(mod);
  const { openFolder, openWorkshop, reinstall, removeMods } = useModActions();

  const setBroken = async (broken: boolean) => {
    try {
      await call("set_mod_broken", { gameId: game.id, dlcName: mod.dlcName, broken });
      patch({ broken });
    } catch (error) {
      showError(error);
    }
  };

  const rows: Row[] = [
    ...optional("Category", mod.category),
    ["Tags", <Tags key="tags" mod={mod} />],
    ["Folder", <Mono key="folder">{fileName(mod.folder)}</Mono>],
    ...optional("Workshop ID", mod.workshopId !== null && <Mono>{mod.workshopId}</Mono>),
    ...optional("Version", mod.version),
    ...optional("Installed", mod.installedAt !== null && date(mod.installedAt)),
    ["Size", bytes(mod.size)],
  ];

  return (
    <>
      <Description mod={mod} />
      <KeyValues rows={rows} />
      <div className="flex flex-wrap gap-2">
        {mod.workshopId !== null && (
          <Button size="sm" icon={ArrowSquareOut} onClick={() => openWorkshop(mod)}>
            Open on Workshop
          </Button>
        )}
        <Button size="sm" icon={FolderOpen} onClick={() => void openFolder(mod)}>
          Open folder
        </Button>
      </div>
      <Button
        variant="link"
        size="sm"
        icon={Flag}
        className="-ml-1.5 self-start"
        onClick={() => void setBroken(!mod.broken)}
      >
        {mod.broken ? "Unmark as broken on my store" : "Mark broken on my store"}
      </Button>
      <Divider />
      <div className="-ml-3.5 flex flex-wrap gap-2">
        {mod.hasArchive && (
          <Button
            variant="ghost"
            size="sm"
            icon={ArrowCounterClockwise}
            disabled={paused}
            onClick={() => void reinstall(mod)}
          >
            Reinstall from kept archive
          </Button>
        )}
        {isSubscription(mod) ? (
          <Button variant="ghost" size="sm" icon={ArrowSquareOut} onClick={() => openWorkshop(mod)}>
            Unsubscribe in Steam
          </Button>
        ) : (
          <Button
            variant="ghost"
            size="sm"
            icon={Trash}
            className="text-danger"
            disabled={paused}
            onClick={() => void removeMods([mod])}
          >
            Remove
          </Button>
        )}
      </div>
    </>
  );
}

/** What the panel shows for a folder Gatecrasher couldn't read. */
export function FolderError({ mod, onRetry }: { mod: Mod; onRetry: () => void }) {
  const { openFolder } = useModActions();
  return (
    <>
      <Text>
        Gatecrasher found this folder but couldn’t read the mod in it. The .XComMod file may be
        missing or damaged, or another program may be using it.
      </Text>
      <KeyValues
        rows={[
          ["Folder", <Mono key="folder">{mod.folder}</Mono>],
          ["Error", mod.error],
        ]}
      />
      <div className="flex gap-2">
        <Button size="sm" icon={FolderOpen} onClick={() => void openFolder(mod)}>
          Open folder
        </Button>
        <Button size="sm" icon={ArrowsClockwise} onClick={onRetry}>
          Try again
        </Button>
      </div>
    </>
  );
}
