import { ChevronDown } from "lucide-react";
import type { SelectHTMLAttributes } from "react";

/**
 * A dialog's drop-down field, its options as children, drawn by Budgeo with its chevron; it
 * shows its error by `aria-invalid`. `className` places it.
 */
export function Select({
  className = "",
  ...props
}: SelectHTMLAttributes<HTMLSelectElement> & { id: string }) {
  return (
    <span className={`relative block ${className}`}>
      <select
        className="h-row w-full appearance-none rounded-ui border border-transparent bg-field pr-8 pl-2.5 text-text outline-none focus:border-accent focus:ring-3 focus:ring-ring aria-invalid:border-negative"
        {...props}
      />
      <ChevronDown
        aria-hidden
        size={16}
        className="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-muted"
      />
    </span>
  );
}
