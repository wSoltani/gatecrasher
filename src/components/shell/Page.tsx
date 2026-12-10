import type { ReactNode } from "react";

import { cn } from "@/lib/cn";

export function Page({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <main
      className={cn("@container flex min-w-0 flex-1 flex-col gap-4 overflow-hidden p-5", className)}
    >
      {children}
    </main>
  );
}

/** The part of a page that scrolls, with room for focus rings at its edges. */
export function PageScroll({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <div className={cn("-mx-5 -mb-5 min-h-0 grow overflow-y-auto px-5 pb-5", className)}>
      {children}
    </div>
  );
}
