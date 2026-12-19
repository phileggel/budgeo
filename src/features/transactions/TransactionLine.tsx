import { memo } from "react";
import { useTranslation } from "react-i18next";
import { Amount } from "../../ui/Amount";
import { StatusBadge } from "../../ui/StatusBadge";
import { COLUMNS, NARROW_COLUMNS } from "./columns";
import { DebitCredit } from "./DebitCredit";
import { statusLabel, type TransactionRow } from "./presenter";

/** One transaction of the list (TRV-010); a click selects it (UXC-360). */
export const TransactionLine = memo(function TransactionLine({
  row,
  position,
  selected,
  narrow,
  formatDate,
  onSelect,
}: {
  row: TransactionRow;
  position: number;
  selected: boolean;
  narrow: boolean;
  formatDate: (date: string) => string;
  onSelect: (id: string) => void;
}) {
  const { t } = useTranslation();
  const status = statusLabel(row.status);
  return (
    <tr
      id={`transactions-row-${row.id}`}
      aria-rowindex={position}
      aria-selected={selected}
      onClick={() => onSelect(row.id)}
      className={`${narrow ? NARROW_COLUMNS : COLUMNS} h-row border-b border-line ${selected ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : "hover:bg-surface-2"}`}
    >
      <td className="font-mono tabular-nums">{formatDate(row.date)}</td>
      <td className="truncate">{row.payee}</td>
      <td className="truncate text-muted">
        {row.transfer ? (
          <span className="italic">
            {t(
              row.transfer.side === "outgoing"
                ? "transactions.transferTo"
                : "transactions.transferFrom",
              { account: row.transfer.account },
            )}
          </span>
        ) : row.lines.length > 0 ? (
          <span className="italic">{t("transactions.split", { count: row.lines.length })}</span>
        ) : (
          row.category
        )}
      </td>
      {!narrow && <td className="truncate text-muted">{row.paymentMethod}</td>}
      <DebitCredit amount={row.amount} />
      <td>{status && <StatusBadge>{t(status)}</StatusBadge>}</td>
      <td className="text-right">
        <Amount amount={row.balance} kind="balance" />
      </td>
    </tr>
  );
});
