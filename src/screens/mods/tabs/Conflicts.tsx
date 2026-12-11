import { Warning } from "@phosphor-icons/react";

import { useLibraryActions } from "@/app/library";
import { Button } from "@/components/ui/button";
import { Mono, Text } from "@/components/ui/text";
import type { Mod } from "@/lib/types";

import { clashesOf } from "./relations";

export function Conflicts({ mod, mods, paused }: { mod: Mod; mods: Mod[]; paused: boolean }) {
  const { setEnabled } = useLibraryActions();
  const clashes = clashesOf(mod, mods);
  const shared = clashes.filter((clash) => clash.others.length > 0).length;

  if (clashes.length === 0) {
    return (
      <Text tone="muted">
        This mod doesn’t replace any of the game’s classes, so it can’t clash this way.
      </Text>
    );
  }

  const turnOff = (target: Mod) => (
    <Button
      size="sm"
      className="self-start"
      disabled={paused}
      onClick={() => void setEnabled([target.key], false, `Turned off ${target.title}`)}
    >
      Turn off {target.title}
    </Button>
  );

  return (
    <>
      <p className="m-0 text-13 leading-5 text-fg-2">
        This mod replaces {clashes.length} of the game’s classes.{" "}
        {shared === 0
          ? "No other mod replaces them."
          : `${shared === 1 ? "One of them is" : `${shared} of them are`} also replaced by another mod, so only one of the two can work.`}
      </p>
      {clashes.map((clash) => (
        <div
          key={clash.baseClass}
          className="flex flex-col gap-2 rounded-md border border-line p-3"
        >
          <Mono className="text-13 text-fg">{clash.baseClass}</Mono>
          {clash.others.length === 0 ? (
            <span className="text-13 text-fg-muted">No other mod replaces it</span>
          ) : (
            <>
              <span className="flex items-center gap-1.5 text-13 text-fg-2">
                <Warning size={14} weight="fill" className="shrink-0 text-warn" />
                Also replaced by
              </span>
              {clash.others.map((other) => (
                <div key={other.key} className="flex min-h-8 items-center gap-2">
                  <span
                    className="min-w-0 grow truncate text-14 font-medium text-fg"
                    title={other.title}
                  >
                    {other.title}
                  </span>
                  {other.enabled ? turnOff(other) : <span className="text-13 text-fg-2">Off</span>}
                </div>
              ))}
              {mod.enabled && clash.others.some((other) => other.enabled) && turnOff(mod)}
            </>
          )}
        </div>
      ))}
    </>
  );
}
