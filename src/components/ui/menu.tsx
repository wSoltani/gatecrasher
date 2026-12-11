import { Menu as BaseMenu } from "@base-ui/react/menu";
import type { Icon } from "@phosphor-icons/react";
import { Check } from "@phosphor-icons/react";
import type { ComponentProps, ReactElement, ReactNode } from "react";

import { cn } from "@/lib/cn";

const CheckMark = () => <Check size={14} weight="bold" />;

export const popupSurface =
  "border-line-3 bg-surface shadow-overlay rounded-lg border p-1 outline-none transition-[opacity,translate] duration-150 data-[ending-style]:opacity-0 data-[ending-style]:duration-100 data-[starting-style]:translate-y-1 data-[starting-style]:opacity-0 motion-reduce:data-[starting-style]:translate-y-0";

interface MenuProps {
  trigger: ReactElement;
  children: ReactNode;
  width?: number;
  align?: "start" | "center" | "end";
  alignOffset?: number;
  side?: "top" | "bottom" | "left" | "right";
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

export function Menu({
  trigger,
  children,
  width = 240,
  align = "start",
  alignOffset,
  side = "bottom",
  open,
  onOpenChange,
}: MenuProps) {
  return (
    <BaseMenu.Root
      open={open}
      onOpenChange={onOpenChange ? (next) => onOpenChange(next) : undefined}
    >
      <BaseMenu.Trigger render={trigger} />
      <BaseMenu.Portal>
        <BaseMenu.Positioner
          align={align}
          alignOffset={alignOffset}
          side={side}
          sideOffset={6}
          className="z-50"
        >
          <BaseMenu.Popup style={{ width }} className={cn(popupSurface, "flex flex-col")}>
            {children}
          </BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.Root>
  );
}

interface MenuItemProps extends Omit<ComponentProps<typeof BaseMenu.Item>, "className"> {
  icon?: Icon;
  description?: ReactNode;
  trailing?: ReactNode;
  danger?: boolean;
  indent?: boolean;
}

export const menuItem =
  "text-14 text-fg data-[highlighted]:bg-menu-hover flex min-h-8 w-full items-center gap-2.5 rounded-sm border-0 bg-transparent px-2.5 text-left leading-none outline-none data-[disabled]:opacity-50";

export function MenuItem({
  icon: Glyph,
  description,
  trailing,
  danger,
  indent,
  children,
  ...props
}: MenuItemProps) {
  return (
    <BaseMenu.Item
      className={cn(menuItem, danger && "text-danger", description && "items-start")}
      {...props}
    >
      {Glyph ? (
        <Glyph
          size={16}
          className={cn(
            "shrink-0",
            danger ? "text-danger" : "text-fg-muted",
            description && "mt-[7px]",
          )}
        />
      ) : (
        indent && <span className="w-4 shrink-0" />
      )}
      <span className="flex grow flex-col gap-[3px] py-1.5">
        <span className={cn(!description && "cap")}>{children}</span>
        {description && <span className="text-12 text-fg-faint">{description}</span>}
      </span>
      {trailing}
    </BaseMenu.Item>
  );
}

export function MenuSeparator() {
  return <BaseMenu.Separator className="my-1 h-px bg-line-2" />;
}

export function MenuGroup({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <BaseMenu.Group>
      <BaseMenu.GroupLabel
        className="px-2.5 pt-2 pb-1 text-12 font-semibold text-fg-faint"
        data-selectable
      >
        {label}
      </BaseMenu.GroupLabel>
      {children}
    </BaseMenu.Group>
  );
}

export function MenuCheckboxItem({
  checked,
  onCheckedChange,
  children,
}: {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  children: ReactNode;
}) {
  return (
    <BaseMenu.CheckboxItem
      checked={checked}
      onCheckedChange={(next) => onCheckedChange(next)}
      closeOnClick={false}
      className={menuItem}
    >
      <span className="flex w-4 shrink-0 justify-center">
        <BaseMenu.CheckboxItemIndicator className="flex text-accent">
          <CheckMark />
        </BaseMenu.CheckboxItemIndicator>
      </span>
      <span className="cap-truncate grow">{children}</span>
    </BaseMenu.CheckboxItem>
  );
}

export function MenuRadioGroup<T extends string>({
  value,
  onValueChange,
  children,
}: {
  value: T;
  onValueChange: (value: T) => void;
  children: ReactNode;
}) {
  return (
    <BaseMenu.RadioGroup value={value} onValueChange={(next) => onValueChange(next as T)}>
      {children}
    </BaseMenu.RadioGroup>
  );
}

export function MenuRadioItem({ value, children }: { value: string; children: ReactNode }) {
  return (
    <BaseMenu.RadioItem value={value} className={menuItem}>
      <span className="flex w-4 shrink-0 justify-center">
        <BaseMenu.RadioItemIndicator className="flex text-accent">
          <CheckMark />
        </BaseMenu.RadioItemIndicator>
      </span>
      <span className="cap-truncate grow">{children}</span>
    </BaseMenu.RadioItem>
  );
}
