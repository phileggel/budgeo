import type { SelectHTMLAttributes } from "react";

/** A dialog's drop-down field, its options as children; it shows its error by `aria-invalid`. */
export function Select({
  className = "",
  ...props
}: SelectHTMLAttributes<HTMLSelectElement> & { id: string }) {
  return (
    <select
      className={`h-row w-full rounded-ui border border-line-strong bg-surface px-2 text-text outline-none focus:border-accent ${className}`}
      {...props}
    />
  );
}
