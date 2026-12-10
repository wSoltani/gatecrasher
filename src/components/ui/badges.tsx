import type { Icon } from "@phosphor-icons/react";
import type { ButtonHTMLAttributes, ReactNode } from "react";

import { cn } from "@/lib/cn";

type Tone = "neutral" | "accent" | "warn" | "danger";

const tagTones: Record<Tone, string> = {
  neutral: "bg-tag text-fg-2",
  accent: "bg-accent-soft text-accent-fg",
  warn: "bg-warn-soft text-warn-fg",
  danger: "bg-danger-soft text-danger",
};

export function Tag({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  return (
    <span
      className={cn(
        "inline-flex h-[22px] shrink-0 items-center rounded-sm px-2 text-12 leading-none font-medium whitespace-nowrap",
        tagTones[tone],
      )}
    >
      <span className="cap">{children}</span>
    </span>
  );
}

const countTones = {
  warn: "bg-warn text-on-warn",
  accent: "bg-accent text-on-accent",
  neutral: "bg-line-3 text-fg",
};

export function Count({ value, tone = "warn" }: { value: number; tone?: keyof typeof countTones }) {
  return (
    <span
      className={cn(
        "inline-flex h-5 min-w-5 shrink-0 items-center justify-center rounded-full px-1.5 text-12 leading-none font-semibold tabular-nums",
        countTones[tone],
      )}
    >
      <span className="cap">{value}</span>
    </span>
  );
}

export function StoreBadge({ children }: { children: ReactNode }) {
  return (
    <span className="inline-flex h-5 shrink-0 items-center rounded-sm bg-line-2 px-1.5 text-11 leading-none font-semibold text-fg-2">
      <span className="cap">{children}</span>
    </span>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-[18px] shrink-0 items-center rounded-sm border border-line-3 px-[5px] font-sans text-11 leading-none text-fg-faint">
      <span className="cap">{children}</span>
    </kbd>
  );
}

interface ChipProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  active?: boolean;
  trailingIcon?: Icon;
}

export function Chip({
  active = false,
  trailingIcon: Trail,
  className,
  children,
  ...props
}: ChipProps) {
  return (
    <button
      type="button"
      aria-pressed={Trail ? undefined : active}
      className={cn(
        "inline-flex h-[30px] shrink-0 items-center gap-1.5 rounded-full border px-3 text-13 leading-none whitespace-nowrap",
        active
          ? "border-transparent bg-accent-selected font-medium text-accent-fg"
          : "border-line-2 bg-transparent font-normal text-fg-2 hover:bg-hover",
        className,
      )}
      {...props}
    >
      <span className="cap">{children}</span>
      {Trail && <Trail size={12} className="shrink-0" />}
    </button>
  );
}

export function Dot() {
  return <span aria-hidden className="inline-block size-1 shrink-0 rounded-full bg-fg-faint" />;
}
