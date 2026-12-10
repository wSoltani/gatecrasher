import { Toast as BaseToast } from "@base-ui/react/toast";
import { CheckCircle, Warning, WarningCircle, X } from "@phosphor-icons/react";

import { cn } from "@/lib/cn";

import { Button, IconButton } from "./button";

type ToastTone = "success" | "warn" | "error";

interface ToastOptions {
  tone?: ToastTone;
  action?: { label: string; run: () => void };
}

const manager = BaseToast.createToastManager();

const icons = { success: CheckCircle, warn: Warning, error: WarningCircle };
const iconTones = { success: "text-accent", warn: "text-warn", error: "text-danger" };

export function toast(message: string, { tone = "success", action }: ToastOptions = {}) {
  manager.add({
    title: message,
    type: tone,
    priority: tone === "error" ? "high" : "low",
    timeout: action || tone === "error" ? 10000 : 5000,
    actionProps: action ? { children: action.label, onClick: action.run } : undefined,
  });
}

function ToastList() {
  const { toasts } = BaseToast.useToastManager();
  return toasts.map((item) => {
    const tone = (item.type as ToastTone | undefined) ?? "success";
    const Glyph = icons[tone];
    return (
      <BaseToast.Root
        key={item.id}
        toast={item}
        className="flex min-h-[52px] w-[380px] items-center gap-2.5 rounded-lg border border-line-3 bg-raised py-2 pr-2 pl-3.5 shadow-overlay transition-[opacity,translate] duration-150 data-[ending-style]:opacity-0 data-[starting-style]:translate-y-1 data-[starting-style]:opacity-0"
      >
        <Glyph
          size={18}
          weight={tone === "success" ? "regular" : "fill"}
          className={cn("shrink-0", iconTones[tone])}
        />
        <BaseToast.Title
          className="m-0 grow text-14 leading-5 font-normal text-fg"
          data-selectable
        />
        {item.actionProps && (
          <BaseToast.Action
            render={<Button variant="link" size="sm" />}
            onClick={(event) => {
              item.actionProps?.onClick?.(event);
              manager.close(item.id);
            }}
          >
            {item.actionProps.children}
          </BaseToast.Action>
        )}
        <BaseToast.Close render={<IconButton icon={X} label="Dismiss" iconSize={16} />} />
      </BaseToast.Root>
    );
  });
}

export function Toaster() {
  return (
    <BaseToast.Provider toastManager={manager}>
      <BaseToast.Portal>
        <BaseToast.Viewport className="fixed right-5 bottom-11 z-[60] flex flex-col gap-2 outline-none">
          <ToastList />
        </BaseToast.Viewport>
      </BaseToast.Portal>
    </BaseToast.Provider>
  );
}
