import type { Icon } from "@phosphor-icons/react";
import {
  ClockCounterClockwise,
  DownloadSimple,
  GearSix,
  ListChecks,
  MagnifyingGlass,
  PuzzlePiece,
  UsersThree,
} from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { NavLink } from "react-router";

import { useLibrary } from "@/app/library";
import { useUi } from "@/app/store";
import { Count, Kbd } from "@/components/ui/badges";
import { cn } from "@/lib/cn";

import { GameSwitch } from "./GameSwitch";

export function Logo({ size = 28 }: { size?: number }) {
  return (
    <div className="flex h-8 items-center gap-2.5 px-1.5">
      <div
        aria-hidden
        style={{ width: size, height: size }}
        className="flex items-center justify-center rounded-md bg-accent font-display text-18 leading-none font-bold text-on-accent"
      >
        <span className="cap">G</span>
      </div>
      <span className="font-display text-20 leading-none font-bold tracking-[0.01em] text-fg">
        Gatecrasher
      </span>
    </div>
  );
}

function NavItem({
  to,
  icon: Glyph,
  badge,
  children,
}: {
  to: string;
  icon: Icon;
  badge?: ReactNode;
  children: string;
}) {
  return (
    <NavLink
      to={to}
      className={({ isActive }) =>
        cn(
          "flex h-9 items-center gap-2.5 rounded-md px-2.5 text-14 leading-none font-medium",
          isActive ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
        )
      }
    >
      {({ isActive }) => (
        <>
          <Glyph
            size={18}
            weight={isActive ? "fill" : "regular"}
            className={cn("shrink-0", isActive && "text-accent")}
          />
          <span className="cap">{children}</span>
          {badge && <span className="ml-auto flex">{badge}</span>}
        </>
      )}
    </NavLink>
  );
}

export function Sidebar() {
  const { data: library } = useLibrary();
  const downloads = useUi(
    (state) => state.downloads.filter((job) => job.status === "running").length,
  );
  const setPaletteOpen = useUi((state) => state.setPaletteOpen);
  const problems = library?.findings.filter((finding) => !finding.ignored).length ?? 0;

  return (
    <aside className="flex w-[232px] shrink-0 flex-col gap-4 border-r border-line bg-sidebar px-3 py-4">
      <Logo />
      <GameSwitch />
      <nav aria-label="Main" className="flex flex-col gap-0.5">
        <NavItem to="/mods" icon={PuzzlePiece}>
          Mods
        </NavItem>
        <NavItem to="/get" icon={DownloadSimple}>
          Get mods
        </NavItem>
        <NavItem to="/profiles" icon={UsersThree}>
          Profiles
        </NavItem>
        <NavItem to="/checks" icon={ListChecks} badge={problems > 0 && <Count value={problems} />}>
          Checks
        </NavItem>
        <NavItem
          to="/activity"
          icon={ClockCounterClockwise}
          badge={downloads > 0 && <Count value={downloads} tone="neutral" />}
        >
          Activity
        </NavItem>
        <NavItem to="/settings" icon={GearSix}>
          Settings
        </NavItem>
      </nav>
      <button
        type="button"
        onClick={() => setPaletteOpen(true)}
        className="mt-auto flex h-9 items-center gap-2 rounded-md border border-line-2 bg-transparent px-2.5 text-13 leading-none text-fg-muted hover:bg-hover"
      >
        <MagnifyingGlass size={16} className="shrink-0" />
        <span className="grow text-left cap">Search or jump</span>
        <Kbd>Ctrl K</Kbd>
      </button>
    </aside>
  );
}
