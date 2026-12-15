import type { Icon } from "@phosphor-icons/react";
import { CopySimple, Minus, Square, X } from "@phosphor-icons/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

import { cn } from "@/lib/cn";
import { inTauri } from "@/lib/ipc";
import { isMac } from "@/lib/platform";

import { Mark } from "./Logo";

function useMaximized(): boolean {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!inTauri) return;
    const appWindow = getCurrentWindow();
    const read = () => void appWindow.isMaximized().then(setMaximized);
    read();
    const stop = appWindow.onResized(read);
    return () => void stop.then((unlisten) => unlisten());
  }, []);
  return maximized;
}

function Control({
  label,
  icon: Glyph,
  danger,
  flipped,
  onClick,
}: {
  label: string;
  icon: Icon;
  danger?: boolean;
  flipped?: boolean;
  onClick: () => Promise<void>;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      tabIndex={-1}
      onClick={() => inTauri && void onClick()}
      className={cn(
        "flex h-full w-[46px] items-center justify-center text-fg-2",
        danger ? "hover:text-white hover:bg-[#c42b1c]" : "hover:bg-hover hover:text-fg",
      )}
    >
      <Glyph size={16} className={cn(flipped && "-scale-x-100")} />
    </button>
  );
}

/** The window's own title bar: the app's name to drag the window by, and the window controls.
 * On a Mac the system draws its own buttons at the left of the bar. */
export function WindowBar() {
  const maximized = useMaximized();
  const appWindow = () => getCurrentWindow();

  return (
    <header className="relative z-[80] flex h-(--window-bar) shrink-0 border-b border-line bg-sidebar">
      <div
        data-tauri-drag-region
        className={cn("flex min-w-0 grow items-center gap-2", isMac ? "pl-[92px]" : "pl-[22px]")}
      >
        <span className="pointer-events-none flex items-center gap-2">
          <Mark size={20} />
          <span className="font-display text-15 leading-none font-bold tracking-[0.01em] text-fg cap">
            Gatecrasher
          </span>
        </span>
      </div>
      {!isMac && (
        <>
          <Control label="Minimize" icon={Minus} onClick={() => appWindow().minimize()} />
          <Control
            label={maximized ? "Restore" : "Maximize"}
            icon={maximized ? CopySimple : Square}
            flipped={maximized}
            onClick={() => appWindow().toggleMaximize()}
          />
          <Control label="Close" icon={X} danger onClick={() => appWindow().close()} />
        </>
      )}
    </header>
  );
}
