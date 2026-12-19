import { CircleCheck, CircleDashed } from "lucide-react";
import type { TransactionStatus } from "../../bindings";

/**
 * The sign before a transaction status (TRV-010, TRV-160): a dashed circle when entered, a
 * ticked circle when cleared, a filled one when reconciled.
 */
export function StatusSign({ status }: { status: TransactionStatus }) {
  if (status === "entered") return <CircleDashed aria-hidden size={14} className="shrink-0" />;
  return (
    <CircleCheck
      aria-hidden
      size={14}
      className={`shrink-0 ${status === "reconciled" ? "fill-current [&>path]:stroke-surface" : ""}`}
    />
  );
}
