import type { ReactNode } from "react";

/** A short status beside an item ("Closed", "Left out of totals"). */
export function StatusBadge({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <span
      className={`rounded-ui border border-line-strong px-1.5 text-small text-muted ${className}`}
    >
      {children}
    </span>
  );
}
