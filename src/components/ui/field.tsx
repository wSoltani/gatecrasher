import { CaretDown, Check, MagnifyingGlass, WarningCircle } from "@phosphor-icons/react";
import { Select as BaseSelect } from "@base-ui/react/select";
import {
  useId,
  type InputHTMLAttributes,
  type ReactNode,
  type Ref,
  type TextareaHTMLAttributes,
} from "react";

import { cn } from "@/lib/cn";

const control =
  "border-line-2 bg-field text-fg placeholder:text-fg-faint block w-full rounded-md border -outline-offset-2 disabled:opacity-45";

export function FieldError({ children }: { children: ReactNode }) {
  return (
    <div role="alert" className="mt-1 flex items-start gap-1.5 text-13 leading-[18px] text-danger">
      <WarningCircle size={14} weight="fill" className="mt-0.5 shrink-0" />
      <span data-selectable>{children}</span>
    </div>
  );
}

interface FieldShellProps {
  label: string;
  error?: ReactNode;
  mono?: boolean;
  className?: string;
}

function FieldShell({
  id,
  label,
  error,
  className,
  children,
}: FieldShellProps & { id: string; children: ReactNode }) {
  return (
    <div className={cn("flex flex-col gap-0.5", className)}>
      <label htmlFor={id} className="text-13 leading-6 font-medium text-fg-2">
        {label}
      </label>
      {children}
      {error && <FieldError>{error}</FieldError>}
    </div>
  );
}

type TextFieldProps = FieldShellProps &
  Omit<InputHTMLAttributes<HTMLInputElement>, "className"> & { ref?: Ref<HTMLInputElement> };

export function TextField({ label, error, mono, className, id, ...props }: TextFieldProps) {
  const autoId = useId();
  const fieldId = id ?? autoId;
  return (
    <FieldShell id={fieldId} label={label} error={error} className={className}>
      <input
        id={fieldId}
        aria-invalid={error ? true : undefined}
        className={cn(
          control,
          "h-9 px-2.5",
          mono ? "font-mono text-13" : "text-14",
          error && "border-danger",
        )}
        {...props}
      />
    </FieldShell>
  );
}

type TextAreaProps = FieldShellProps &
  Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "className"> & {
    ref?: Ref<HTMLTextAreaElement>;
  };

export function TextArea({ label, error, mono, className, id, ...props }: TextAreaProps) {
  const autoId = useId();
  const fieldId = id ?? autoId;
  return (
    <FieldShell id={fieldId} label={label} error={error} className={className}>
      <textarea
        id={fieldId}
        aria-invalid={error ? true : undefined}
        className={cn(
          control,
          "resize-none px-2.5 py-[9px] leading-5",
          mono ? "font-mono text-13" : "text-14",
          error && "border-danger",
        )}
        {...props}
      />
    </FieldShell>
  );
}

interface SearchFieldProps {
  label: string;
  value: string;
  onValueChange: (value: string) => void;
  className?: string;
  ref?: Ref<HTMLInputElement>;
}

export function SearchField({ label, value, onValueChange, className, ref }: SearchFieldProps) {
  return (
    <label
      className={cn(
        "flex h-9 shrink-0 items-center gap-2 rounded-md border border-line-2 bg-field px-2.5 text-fg-faint focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-accent",
        className,
      )}
    >
      <MagnifyingGlass size={16} className="shrink-0" />
      <input
        ref={ref}
        type="search"
        aria-label={label}
        placeholder={label}
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        className="min-w-0 grow appearance-none border-0 bg-transparent p-0 text-14 text-fg outline-none placeholder:text-fg-faint [&::-webkit-search-cancel-button]:hidden"
      />
    </label>
  );
}

interface SelectProps<T extends string> {
  label: string;
  value: T;
  onValueChange: (value: T) => void;
  options: readonly { value: T; label: string }[];
  className?: string;
  disabled?: boolean;
}

export function Select<T extends string>({
  label,
  value,
  onValueChange,
  options,
  className,
  disabled,
}: SelectProps<T>) {
  return (
    <BaseSelect.Root
      value={value}
      onValueChange={(next) => next !== null && onValueChange(next as T)}
      items={options}
      disabled={disabled}
    >
      <BaseSelect.Trigger
        aria-label={label}
        className={cn(
          "inline-flex h-9 items-center justify-between gap-2 rounded-md border border-line-2 bg-field px-2.5 text-14 leading-none text-fg data-[disabled]:opacity-45",
          className,
        )}
      >
        <BaseSelect.Value className="cap" />
        <BaseSelect.Icon className="flex text-fg-muted">
          <CaretDown size={14} />
        </BaseSelect.Icon>
      </BaseSelect.Trigger>
      <BaseSelect.Portal>
        <BaseSelect.Positioner sideOffset={4} alignItemWithTrigger={false} className="z-50">
          <BaseSelect.Popup className="max-h-72 min-w-(--anchor-width) overflow-y-auto rounded-lg border border-line-3 bg-surface p-1 shadow-overlay transition-[opacity,translate] duration-150 data-[ending-style]:opacity-0 data-[starting-style]:translate-y-1 data-[starting-style]:opacity-0">
            {options.map((option) => (
              <BaseSelect.Item
                key={option.value}
                value={option.value}
                className="flex min-h-8 items-center gap-2.5 rounded-sm px-2.5 text-14 leading-none text-fg outline-none data-[highlighted]:bg-menu-hover"
              >
                <BaseSelect.ItemText className="grow">{option.label}</BaseSelect.ItemText>
                <BaseSelect.ItemIndicator className="flex text-fg-muted">
                  <Check size={14} />
                </BaseSelect.ItemIndicator>
              </BaseSelect.Item>
            ))}
          </BaseSelect.Popup>
        </BaseSelect.Positioner>
      </BaseSelect.Portal>
    </BaseSelect.Root>
  );
}
