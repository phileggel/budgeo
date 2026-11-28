import type { ReactNode } from "react";

/** A key hint, as shown beside an action. */
export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="rounded-ui border border-b-2 border-line-strong bg-surface px-1 font-mono text-small">
      {children}
    </kbd>
  );
}
