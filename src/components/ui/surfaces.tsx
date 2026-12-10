import type { Icon } from "@phosphor-icons/react";
import { CircleNotch, FileZip, PuzzlePiece, Warning, WarningCircle } from "@phosphor-icons/react";
import type { CSSProperties, HTMLAttributes, ReactNode } from "react";
import { useState } from "react";

import { cn } from "@/lib/cn";

type BarTone = "neutral" | "warn" | "danger";

const barTones: Record<BarTone, { surface: string; icon: string }> = {
  neutral: { surface: "bg-surface", icon: "text-accent" },
  warn: { surface: "bg-warn-soft", icon: "text-warn" },
  danger: { surface: "bg-danger-soft", icon: "text-danger" },
};

export function Bar({
  icon: Glyph,
  tone = "neutral",
  actions,
  children,
}: {
  icon: Icon;
  tone?: BarTone;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div
      role="status"
      className={cn(
        "flex min-h-12 shrink-0 items-center gap-2.5 border-b border-line py-1.5 pr-3 pl-5",
        barTones[tone].surface,
      )}
    >
      <Glyph
        size={18}
        weight={tone === "neutral" ? "regular" : "fill"}
        className={cn("shrink-0", barTones[tone].icon)}
      />
      <span className="grow text-14 leading-5 text-fg" data-selectable>
        {children}
      </span>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </div>
  );
}

export function Panel({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cn("rounded-lg border border-line bg-sidebar px-5 py-4", className)}
      {...props}
    />
  );
}

export function Divider() {
  return <div className="h-px shrink-0 bg-line" />;
}

export function Skeleton({ className, style }: { className?: string; style?: CSSProperties }) {
  return (
    <div aria-hidden style={style} className={cn("shrink-0 rounded-sm bg-skeleton", className)} />
  );
}

export function Spinner({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <CircleNotch
      size={size}
      aria-hidden
      className={cn("shrink-0 animate-spin text-accent motion-reduce:animate-none", className)}
    />
  );
}

export function Progress({
  value,
  label,
  className,
}: {
  value: number;
  label: string;
  className?: string;
}) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn("h-1 w-full overflow-hidden rounded-full bg-line-2", className)}
    >
      <div className="h-1 bg-accent" style={{ width: `${Math.min(100, Math.max(0, value))}%` }} />
    </div>
  );
}

export function DropArea({
  title,
  description,
  active = false,
  icon: Glyph = FileZip,
  className,
  children,
}: {
  title: string;
  description?: ReactNode;
  active?: boolean;
  icon?: Icon;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div
      className={cn(
        "flex min-h-40 flex-col items-center justify-center gap-3 rounded-lg border border-dashed p-5 text-center",
        active ? "border-accent bg-accent-soft" : "border-line-3 bg-transparent",
        className,
      )}
    >
      <Glyph size={28} className={active ? "text-accent" : "text-fg-muted"} />
      <div className="flex flex-col items-center gap-1">
        <span className="text-14 font-medium text-fg">{title}</span>
        {description && <span className="text-13 text-fg-faint">{description}</span>}
      </div>
      {children && <div className="flex gap-2">{children}</div>}
    </div>
  );
}

export function ModArt({
  src,
  width = 84,
  height = 50,
  className,
}: {
  src?: string | null;
  width?: number;
  height?: number;
  className?: string;
}) {
  const [failed, setFailed] = useState<string | null>(null);
  const style = { width, height };
  if (src && src !== failed) {
    return (
      <img
        src={src}
        alt=""
        loading="lazy"
        draggable={false}
        onError={() => setFailed(src)}
        style={style}
        className={cn("shrink-0 rounded-sm bg-raised object-cover", className)}
      />
    );
  }
  return (
    <div
      aria-hidden
      style={style}
      className={cn(
        "flex shrink-0 items-center justify-center rounded-sm bg-raised text-fg-faint",
        className,
      )}
    >
      <PuzzlePiece size={20} />
    </div>
  );
}

export function ProblemText({
  tone = "warn",
  className,
  children,
}: {
  tone?: "warn" | "danger";
  className?: string;
  children: ReactNode;
}) {
  const Glyph = tone === "warn" ? Warning : WarningCircle;
  return (
    <span className={cn("flex items-center gap-1 text-12 leading-4 text-fg-2", className)}>
      <Glyph
        size={14}
        weight="fill"
        className={cn("shrink-0", tone === "warn" ? "text-warn" : "text-danger")}
      />
      <span className="truncate">{children}</span>
    </span>
  );
}

/** A problem the person has to read before going on, shown where it happened. */
export function ErrorBlock({ actions, children }: { actions?: ReactNode; children: ReactNode }) {
  return (
    <div role="alert" className="flex flex-col gap-2.5 rounded-md bg-danger-soft p-3">
      <div className="flex items-start gap-2.5">
        <WarningCircle size={18} weight="fill" className="mt-px shrink-0 text-danger" />
        <span className="grow text-14 leading-5 text-fg" data-selectable>
          {children}
        </span>
      </div>
      {actions && <div className="flex gap-2 pl-7">{actions}</div>}
    </div>
  );
}

export function EmptyState({
  icon: Glyph,
  title,
  description,
  className,
  children,
}: {
  icon: Icon;
  title: string;
  description?: ReactNode;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div
      className={cn(
        "flex grow flex-col items-center justify-center gap-2.5 p-6 text-center",
        className,
      )}
    >
      <Glyph size={28} className="text-fg-muted" />
      <h2 className="m-0 font-display text-20 leading-6 font-bold text-fg">{title}</h2>
      {description && (
        <p className="m-0 max-w-[460px] text-14 leading-5 text-fg-muted">{description}</p>
      )}
      {children && <div className="flex gap-2 pt-1">{children}</div>}
    </div>
  );
}
