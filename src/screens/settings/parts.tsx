import { CheckCircle, WarningCircle } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import { cn } from "@/lib/cn";

/** One setting: its name, its value, and what can be done with it. */
export function Row({
  label,
  description,
  actions,
  children,
}: {
  label: string;
  description?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="grid min-h-11 grid-cols-[150px_minmax(0,1fr)_auto] items-center gap-3 border-b border-line py-2">
      <span className="text-13 text-fg-faint">{label}</span>
      <div className="flex min-w-0 flex-col gap-0.5">
        <div className="text-14 leading-5 text-fg">{children}</div>
        {description && <span className="text-12 leading-4 text-fg-faint">{description}</span>}
      </div>
      {actions && <div className="flex items-center gap-1.5">{actions}</div>}
    </div>
  );
}

export function StatusLine({
  tone = "ok",
  className,
  children,
}: {
  tone?: "ok" | "bad";
  className?: string;
  children: ReactNode;
}) {
  const Icon = tone === "ok" ? CheckCircle : WarningCircle;
  return (
    <span
      role="status"
      className={cn("flex items-center gap-1.5 text-13 leading-5 text-fg-2", className)}
    >
      <Icon size={16} className={cn("shrink-0", tone === "ok" ? "text-accent" : "text-danger")} />
      <span>{children}</span>
    </span>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2.5">
      <h3 className="m-0 text-14 leading-5 font-semibold text-fg">{title}</h3>
      {children}
    </div>
  );
}
