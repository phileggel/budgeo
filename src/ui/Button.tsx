import type { ButtonHTMLAttributes } from "react";

type Variant = "primary" | "secondary" | "danger";

const look: Record<Variant, string> = {
  primary: "border-accent bg-accent text-on-accent enabled:hover:brightness-110",
  secondary: "border-line-strong bg-surface text-text enabled:hover:bg-surface-2",
  danger: "border-negative bg-negative text-on-negative enabled:hover:brightness-110",
};

/** A Graphite button: 28 px high, square corners, one of three kinds. */
export function Button({
  variant = "secondary",
  className = "",
  type = "button",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  return (
    <button
      type={type}
      data-variant={variant}
      className={`inline-flex h-row items-center gap-1.5 rounded-ui border px-3 font-medium focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:cursor-not-allowed disabled:opacity-50 ${look[variant]} ${className}`}
      {...props}
    />
  );
}
