import { Switch as BaseSwitch } from "@base-ui/react/switch";

import { cn } from "@/lib/cn";

interface SwitchProps {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
  className?: string;
}

export function Switch({ checked, onCheckedChange, label, disabled, className }: SwitchProps) {
  return (
    <BaseSwitch.Root
      checked={checked}
      onCheckedChange={(next) => onCheckedChange(next)}
      disabled={disabled}
      aria-label={label}
      className={cn(
        "group inline-flex h-6 w-10 shrink-0 items-center justify-center rounded-full border-0 bg-transparent p-0 data-[disabled]:opacity-45",
        className,
      )}
    >
      <span className="relative block h-5 w-9 rounded-full bg-switch-off group-data-[checked]:bg-accent">
        <BaseSwitch.Thumb className="absolute top-0.5 left-0.5 block size-4 rounded-full bg-knob-off data-[checked]:left-4.5 data-[checked]:bg-on-accent" />
      </span>
    </BaseSwitch.Root>
  );
}
