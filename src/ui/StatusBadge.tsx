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
    <span className={`rounded-full bg-surface-2 px-2 py-0.5 text-small text-muted ${className}`}>
      {children}
    </span>
  );
}
