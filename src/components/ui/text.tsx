import { Fragment, type ReactNode } from "react";

import { cn } from "@/lib/cn";
import { wordJoins } from "@/lib/format";

export function PageTitle({
  children,
  description,
}: {
  children: ReactNode;
  description?: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <h1 className="m-0 font-display text-30 leading-none font-bold text-fg">{children}</h1>
      {description && <p className="m-0 text-14 leading-5 text-fg-muted">{description}</p>}
    </div>
  );
}

export function PageHead({
  title,
  description,
  children,
}: {
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="flex min-h-9 shrink-0 items-center justify-between gap-4">
      <PageTitle description={description}>{title}</PageTitle>
      {children && <div className="flex items-center gap-2">{children}</div>}
    </div>
  );
}

export function SectionTitle({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <h2
      className={cn(
        "m-0 flex items-center gap-2 font-display text-20 leading-6 font-bold text-fg",
        className,
      )}
    >
      {children}
    </h2>
  );
}

export function Text({
  tone = "secondary",
  className,
  children,
}: {
  tone?: "primary" | "secondary" | "muted" | "faint";
  className?: string;
  children: ReactNode;
}) {
  const tones = {
    primary: "text-fg",
    secondary: "text-fg-2",
    muted: "text-fg-muted",
    faint: "text-fg-faint",
  };
  return (
    <p className={cn("m-0 text-14 leading-5", tones[tone], className)} data-selectable>
      {children}
    </p>
  );
}

export function Mono({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <span className={cn("font-mono text-12 text-fg-2", className)} data-selectable>
      {children}
    </span>
  );
}

export function KeyValues({
  rows,
  keyWidth = 120,
}: {
  rows: readonly (readonly [string, ReactNode])[];
  keyWidth?: number;
}) {
  return (
    <dl
      className="m-0 grid gap-x-3 gap-y-2 text-13 leading-5"
      style={{ gridTemplateColumns: `${keyWidth}px minmax(0, 1fr)` }}
    >
      {rows.map(([key, value]) => (
        <div key={key} className="contents">
          <dt className="text-fg-faint">{key}</dt>
          <dd className="m-0 min-w-0 break-words text-fg-2">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A name that may wrap where its words join, for names written without spaces. */
export function Breakable({ name }: { name: string }) {
  return wordJoins(name).map((part, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {part}
    </Fragment>
  ));
}
