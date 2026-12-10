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
        "group inline-flex h-6 w-9 shrink-0 items-center justify-center rounded-full border-0 bg-transparent p-0 data-[disabled]:opacity-45",
        className,
      )}
    >
      <span className="relative block h-5 w-9 rounded-full bg-switch-off transition-colors duration-[120ms] ease-out group-data-[checked]:bg-accent motion-reduce:transition-none">
        <BaseSwitch.Thumb className="absolute top-0.5 left-0.5 block size-4 rounded-full bg-knob-off transition-[translate,background-color] duration-[120ms] ease-out data-[checked]:translate-x-4 data-[checked]:bg-on-accent motion-reduce:transition-none" />
      </span>
    </BaseSwitch.Root>
  );
}
