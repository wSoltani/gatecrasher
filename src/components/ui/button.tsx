import type { Icon } from "@phosphor-icons/react";
import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes, Ref } from "react";

import { cn } from "@/lib/cn";

const button = cva(
  "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md border leading-none whitespace-nowrap disabled:opacity-45 aria-disabled:opacity-45",
  {
    variants: {
      variant: {
        primary:
          "border-accent bg-accent font-semibold text-on-accent enabled:hover:brightness-110",
        secondary: "border-line-3 bg-raised font-medium text-fg enabled:hover:bg-line-2",
        ghost: "border-transparent bg-transparent font-medium text-fg-2 enabled:hover:bg-raised",
        link: "border-transparent bg-transparent font-medium text-link enabled:hover:underline",
        danger: "border-danger bg-danger font-semibold text-on-danger enabled:hover:brightness-110",
      },
      size: {
        sm: "h-8 px-3 text-13",
        md: "h-9 px-3.5 text-14",
        lg: "h-10 px-4.5 text-15",
      },
      full: { true: "w-full" },
    },
    compoundVariants: [{ variant: "link", class: "px-1.5" }],
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

export interface ButtonProps
  extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof button> {
  icon?: Icon;
  iconWeight?: "regular" | "fill";
  trailingIcon?: Icon;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({
  variant,
  size,
  full,
  icon: Lead,
  iconWeight = "regular",
  trailingIcon: Trail,
  className,
  children,
  type = "button",
  ...props
}: ButtonProps) {
  return (
    <button type={type} className={cn(button({ variant, size, full }), className)} {...props}>
      {Lead && <Lead size={size === "sm" ? 15 : 16} weight={iconWeight} className="shrink-0" />}
      <span className="cap">{children}</span>
      {Trail && <Trail size={14} className="shrink-0" />}
    </button>
  );
}

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: Icon;
  label: string;
  size?: 24 | 32 | 36;
  iconSize?: number;
  outlined?: boolean;
  ref?: Ref<HTMLButtonElement>;
}

export function IconButton({
  icon: Glyph,
  label,
  size = 32,
  iconSize = 18,
  outlined = false,
  className,
  type = "button",
  ...props
}: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      style={{ width: size, height: size }}
      className={cn(
        "inline-flex shrink-0 items-center justify-center rounded-md text-fg-muted enabled:hover:bg-raised enabled:hover:text-fg disabled:opacity-45 data-[popup-open]:bg-raised",
        outlined ? "border border-line-3 bg-raised" : "border-0 bg-transparent",
        className,
      )}
      {...props}
    >
      <Glyph size={iconSize} />
    </button>
  );
}
