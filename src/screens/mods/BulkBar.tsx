import { ToggleLeft, ToggleRight, Trash } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { plural } from "@/lib/format";
import type { Mod } from "@/lib/types";

import { isSubscription, useModActions } from "./actions";

export function BulkBar({
  mods,
  paused,
  onClear,
}: {
  mods: Mod[];
  paused: boolean;
  onClear: () => void;
}) {
  const { turn, removeMods } = useModActions();
  const removable = mods.filter((mod) => !isSubscription(mod));

  return (
    <div
      role="toolbar"
      aria-label="Selected mods"
      className="flex h-12 shrink-0 items-center gap-2 rounded-lg border border-line-3 bg-raised pr-2 pl-3.5"
    >
      <span className="grow text-14 font-medium text-fg" role="status">
        {plural(mods.length, "mod")} selected
      </span>
      <Button size="sm" icon={ToggleRight} disabled={paused} onClick={() => turn(mods, true)}>
        Turn on
      </Button>
      <Button size="sm" icon={ToggleLeft} disabled={paused} onClick={() => turn(mods, false)}>
        Turn off
      </Button>
      <Button
        size="sm"
        icon={Trash}
        disabled={paused || removable.length === 0}
        onClick={() => void removeMods(removable).then((removed) => removed && onClear())}
      >
        Remove
      </Button>
      <span aria-hidden className="mx-1 h-5 w-px bg-line-3" />
      <Button variant="ghost" size="sm" onClick={onClear}>
        Clear selection
      </Button>
    </div>
  );
}
