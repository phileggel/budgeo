import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import type { TransactionStatus } from "../../bindings";
import { PlainButton } from "../../ui/PlainButton";
import { SHELL_KEYS_ACT } from "../../ui/shortcuts";
import { statusLabel } from "./presenter";
import { StatusSign } from "./StatusSign";

const STATUSES: TransactionStatus[] = ["entered", "cleared", "reconciled"];

/**
 * The transaction statuses' filter (TRV-160): one toggle button a status, on while its
 * transactions are shown; a click or Space turns it on or off (TRV-230, UXC-230). An off one is
 * drawn dashed.
 */
export function StatusToggles({
  statuses,
  onChange,
  onKeyDown,
}: {
  statuses: Record<TransactionStatus, boolean>;
  onChange: (statuses: Record<TransactionStatus, boolean>) => void;
  /** TRV-110, TRV-230: Escape sets the filter back; Enter does nothing. */
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
}) {
  const { t } = useTranslation();
  return (
    <fieldset
      aria-label={t("transactions.filterStatuses")}
      className="m-0 flex items-center gap-1 border-0 p-0"
    >
      {STATUSES.map((status) => {
        const on = statuses[status];
        return (
          <PlainButton
            key={status}
            id={`transactions-filter-${status}`}
            // TRV-230: the shell's keys keep their meaning on a status's button.
            {...SHELL_KEYS_ACT}
            aria-pressed={on}
            onClick={() => onChange({ ...statuses, [status]: !on })}
            onKeyDown={onKeyDown}
            className={`flex h-row items-center gap-1.5 rounded-ui border px-2.5 hover:bg-bg-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent ${on ? "border-transparent bg-field text-text" : "border-dashed border-line-strong text-muted"}`}
          >
            <StatusSign status={status} />
            {t(statusLabel(status))}
          </PlainButton>
        );
      })}
    </fieldset>
  );
}
