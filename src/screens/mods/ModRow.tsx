import {
  ArrowCounterClockwise,
  ArrowSquareOut,
  CheckSquare,
  DotsThree,
  FolderOpen,
  SlidersHorizontal,
  Trash,
} from "@phosphor-icons/react";
import { memo, type KeyboardEvent, type MouseEvent } from "react";

import { Tag } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { CheckboxBox } from "@/components/ui/choice";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { ModArt, ProblemText } from "@/components/ui/surfaces";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/cn";
import { sourceName } from "@/lib/format";
import { imageUrl } from "@/lib/ipc";
import type { Mod } from "@/lib/types";

import { isSubscription } from "./actions";

export interface RowHandlers {
  onOpen: (mod: Mod, event: MouseEvent | KeyboardEvent) => void;
  onCheck: (mod: Mod, checked: boolean) => void;
  onToggle: (mod: Mod, enabled: boolean) => void;
  onOpenFolder: (mod: Mod) => void;
  onOpenWorkshop: (mod: Mod) => void;
  onReinstall: (mod: Mod) => void;
  onEditConfig: (mod: Mod) => void;
  onRemove: (mod: Mod) => void;
}

interface ModRowProps extends RowHandlers {
  mod: Mod;
  problem: string | null;
  selected: boolean;
  /** `null` while nothing is ticked, so the tick boxes stay out of the way. */
  checked: boolean | null;
  paused: boolean;
}

export const ModRow = memo(function ModRow({
  mod,
  problem,
  selected,
  checked,
  paused,
  onOpen,
  onCheck,
  onToggle,
  onOpenFolder,
  onOpenWorkshop,
  onReinstall,
  onEditConfig,
  onRemove,
}: ModRowProps) {
  const failed = mod.error !== null;

  return (
    <div
      role="row"
      tabIndex={0}
      aria-selected={selected}
      data-mod={mod.key}
      onClick={(event) => onOpen(mod, event)}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onOpen(mod, event);
        }
      }}
      className={cn(
        "flex h-16 cursor-pointer items-center gap-3.5 rounded-md px-3 outline-offset-[-2px]",
        selected ? "bg-selected" : "hover:bg-hover",
      )}
    >
      {checked !== null && (
        <span
          className="flex size-6 shrink-0 items-center justify-center"
          onClick={(event) => event.stopPropagation()}
        >
          <CheckboxBox
            label={`Select ${mod.title}`}
            checked={checked}
            onCheckedChange={(next) => onCheck(mod, next)}
          />
        </span>
      )}
      <ModArt src={mod.image && imageUrl(mod.image)} />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <span
          className={cn(
            "truncate text-14 leading-[18px] font-medium",
            mod.enabled ? "text-fg" : "text-fg-muted",
          )}
          title={mod.title}
        >
          {mod.title}
        </span>
        {failed ? (
          <ProblemText tone="danger">Couldn’t read this mod’s folder</ProblemText>
        ) : problem ? (
          <ProblemText>{problem}</ProblemText>
        ) : (
          <span className="truncate font-mono text-12 leading-4 text-fg-faint">{mod.dlcName}</span>
        )}
      </div>
      {failed ? (
        <span onClick={(event) => event.stopPropagation()}>
          <Button size="sm" icon={FolderOpen} onClick={() => onOpenFolder(mod)}>
            Open folder
          </Button>
        </span>
      ) : (
        <>
          <span className="flex items-center gap-3.5 @max-[700px]:hidden">
            {mod.broken && <Tag tone="warn">Broken here</Tag>}
            <Tag>{sourceName(mod.source)}</Tag>
            {mod.requiresXpack && <Tag>WotC</Tag>}
          </span>
          <span className="flex" onClick={(event) => event.stopPropagation()}>
            <Switch
              label={mod.title}
              checked={mod.enabled}
              disabled={paused}
              onCheckedChange={(next) => onToggle(mod, next)}
            />
          </span>
        </>
      )}
      <span className="flex" onClick={(event) => event.stopPropagation()}>
        <Menu
          width={260}
          align="end"
          trigger={<IconButton icon={DotsThree} label={`More for ${mod.title}`} />}
        >
          <MenuItem icon={FolderOpen} onClick={() => onOpenFolder(mod)}>
            Open folder
          </MenuItem>
          {mod.workshopId !== null && (
            <MenuItem icon={ArrowSquareOut} onClick={() => onOpenWorkshop(mod)}>
              Open on Workshop
            </MenuItem>
          )}
          {mod.hasArchive && (
            <MenuItem
              icon={ArrowCounterClockwise}
              disabled={paused}
              onClick={() => onReinstall(mod)}
            >
              Reinstall
            </MenuItem>
          )}
          {mod.configFiles.length > 0 && (
            <MenuItem icon={SlidersHorizontal} onClick={() => onEditConfig(mod)}>
              Edit config
            </MenuItem>
          )}
          <MenuItem icon={CheckSquare} onClick={() => onCheck(mod, true)}>
            Select
          </MenuItem>
          <MenuSeparator />
          {isSubscription(mod) ? (
            <MenuItem icon={ArrowSquareOut} onClick={() => onOpenWorkshop(mod)}>
              Unsubscribe in Steam
            </MenuItem>
          ) : (
            <MenuItem icon={Trash} danger disabled={paused} onClick={() => onRemove(mod)}>
              Remove
            </MenuItem>
          )}
        </Menu>
      </span>
    </div>
  );
});
