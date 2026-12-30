import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import { Radio as BaseRadio } from "@base-ui/react/radio";
import { RadioGroup as BaseRadioGroup } from "@base-ui/react/radio-group";
import { Check } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import { cn } from "@/lib/cn";

function ChoiceLabel({
  control,
  label,
  description,
  className,
}: {
  control: ReactNode;
  label: ReactNode;
  description?: ReactNode;
  className?: string;
}) {
  return (
    <label
      className={cn(
        "flex min-h-6 gap-2.5 text-14 text-fg",
        description ? "items-start" : "items-center",
        className,
      )}
    >
      <span className={cn("flex", description && "mt-0.5")}>{control}</span>
      <span className="flex flex-col gap-0.5 leading-5">
        {label}
        {description && <span className="text-13 leading-[18px] text-fg-faint">{description}</span>}
      </span>
    </label>
  );
}

const box =
  "border-line-3 bg-field data-[checked]:bg-accent data-[checked]:text-on-accent inline-flex size-4 shrink-0 items-center justify-center border p-0 data-[checked]:border-accent data-[disabled]:opacity-45";

interface CheckboxProps {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
}

export function CheckboxBox({
  checked,
  onCheckedChange,
  disabled,
  label,
}: CheckboxProps & { label?: string }) {
  return (
    <BaseCheckbox.Root
      checked={checked}
      onCheckedChange={(next) => onCheckedChange(next)}
      disabled={disabled}
      aria-label={label}
      className={cn(box, "rounded-sm")}
    >
      <BaseCheckbox.Indicator className="flex">
        <Check size={12} weight="bold" />
      </BaseCheckbox.Indicator>
    </BaseCheckbox.Root>
  );
}

export function Checkbox({
  label,
  description,
  className,
  ...props
}: CheckboxProps & { label: ReactNode; description?: ReactNode; className?: string }) {
  return (
    <ChoiceLabel
      control={<CheckboxBox {...props} />}
      label={label}
      description={description}
      className={className}
    />
  );
}

interface RadioGroupProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  label: string;
  children: ReactNode;
  className?: string;
  disabled?: boolean;
}

export function RadioGroup<T extends string>({
  value,
  onValueChange,
  label,
  children,
  className,
  disabled,
}: RadioGroupProps<T>) {
  return (
    <BaseRadioGroup
      value={value}
      onValueChange={(next) => onValueChange(next as T)}
      aria-label={label}
      disabled={disabled}
      className={cn("flex flex-col gap-2.5", className)}
    >
      {children}
    </BaseRadioGroup>
  );
}

export function Radio({
  value,
  label,
  description,
  disabled,
}: {
  value: string;
  label: ReactNode;
  description?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <ChoiceLabel
      control={
        <BaseRadio.Root value={value} disabled={disabled} className={cn(box, "rounded-full")}>
          <BaseRadio.Indicator className="block size-1.5 rounded-full bg-on-accent" />
        </BaseRadio.Root>
      }
      label={label}
      description={description}
    />
  );
}
