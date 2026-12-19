import type { ReactNode } from "react";

/** A key hint, as shown beside an action. */
export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="rounded-[5px] border border-b-2 border-line-strong bg-surface-2 px-1 text-small text-text">
      {children}
    </kbd>
  );
}
