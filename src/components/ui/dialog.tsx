import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { X } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import { cn } from "@/lib/cn";

import { IconButton } from "./button";

interface DialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description?: ReactNode;
  footer?: ReactNode;
  width?: number;
  dismissible?: boolean;
  children?: ReactNode;
}

export const scrim =
  "bg-scrim fixed inset-0 z-40 transition-opacity duration-150 data-[ending-style]:opacity-0 data-[starting-style]:opacity-0";

export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  footer,
  width = 560,
  dismissible = true,
  children,
}: DialogProps) {
  return (
    <BaseDialog.Root
      open={open}
      onOpenChange={(next) => onOpenChange(next)}
      disablePointerDismissal={!dismissible}
    >
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={scrim} />
        <BaseDialog.Popup
          style={{ width }}
          className={cn(
            "fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100vh-80px)] max-w-[calc(100vw-48px)] -translate-x-1/2 -translate-y-1/2 flex-col rounded-lg border border-line-2 bg-surface shadow-overlay outline-none",
            "transition-[opacity,translate] duration-150 data-[ending-style]:opacity-0 data-[starting-style]:translate-y-[calc(-50%+4px)] data-[starting-style]:opacity-0",
          )}
        >
          <div className={cn("flex items-start gap-3 pt-5 pr-4 pl-6", !children && "pb-5")}>
            <div className="flex grow flex-col gap-1.5">
              <BaseDialog.Title className="m-0 font-display text-24 leading-7 font-bold text-fg">
                {title}
              </BaseDialog.Title>
              {description && (
                <BaseDialog.Description
                  className="m-0 text-14 leading-5 text-fg-muted"
                  data-selectable
                >
                  {description}
                </BaseDialog.Description>
              )}
            </div>
            <BaseDialog.Close render={<IconButton icon={X} label="Close" />} />
          </div>
          {children && (
            <div className="flex min-h-0 flex-col gap-3.5 overflow-y-auto px-6 pt-4 pb-5">
              {children}
            </div>
          )}
          {footer && (
            <div className="flex items-center justify-end gap-2 border-t border-line px-6 py-3.5">
              {footer}
            </div>
          )}
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
