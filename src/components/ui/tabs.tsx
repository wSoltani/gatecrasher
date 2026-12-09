import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import type { ReactNode } from "react";

import { cn } from "@/lib/cn";

import { Count } from "./badges";

export interface TabItem<T extends string> {
  value: T;
  label: string;
  count?: number;
}

interface TabsProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  items: readonly TabItem<T>[];
  children?: ReactNode;
  className?: string;
  listClassName?: string;
}

export function Tabs<T extends string>({
  value,
  onValueChange,
  items,
  children,
  className,
  listClassName,
}: TabsProps<T>) {
  return (
    <BaseTabs.Root
      value={value}
      onValueChange={(next) => onValueChange(next as T)}
      className={cn("flex min-h-0 flex-col", className)}
    >
      <BaseTabs.List className={cn("flex shrink-0 gap-6 border-b border-line", listClassName)}>
        {items.map((item) => (
          <BaseTabs.Tab
            key={item.value}
            value={item.value}
            className="inline-flex h-10 shrink-0 items-center gap-1.5 rounded-none border-0 border-b-2 border-transparent bg-transparent p-0 pt-0.5 text-14 leading-none font-normal text-fg-muted hover:text-fg aria-selected:border-accent aria-selected:font-medium aria-selected:text-fg"
          >
            <span className="cap">{item.label}</span>
            {item.count ? <Count value={item.count} /> : null}
          </BaseTabs.Tab>
        ))}
      </BaseTabs.List>
      {children}
    </BaseTabs.Root>
  );
}

export function TabPanel({
  value,
  className,
  children,
}: {
  value: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <BaseTabs.Panel value={value} className={cn("min-h-0 grow outline-offset-[-2px]", className)}>
      {children}
    </BaseTabs.Panel>
  );
}
