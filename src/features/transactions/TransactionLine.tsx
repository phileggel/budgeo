import { ArrowRightLeft, Split } from "lucide-react";
import { memo, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Amount } from "../../ui/Amount";
import { COLUMNS, NARROW_COLUMNS } from "./columns";
import { DebitCredit } from "./DebitCredit";
import { statusLabel, type TransactionRow } from "./presenter";
import { StatusSign } from "./StatusSign";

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
  return (
    <tr
      id={`transactions-row-${row.id}`}
      aria-rowindex={position}
      aria-selected={selected}
      onClick={() => onSelect(row.id)}
      className={`${narrow ? NARROW_COLUMNS : COLUMNS} h-row rounded-ui ${selected ? "bg-accent-soft" : "hover:bg-bg-hover"}`}
    >
      <td className="tabular-nums">{formatDate(row.date)}</td>
      <td className="truncate font-medium">{row.payee}</td>
      <td className="truncate text-muted">
        {row.transfer ? (
          <Marked sign={<ArrowRightLeft aria-hidden size={14} className="shrink-0" />}>
            {t(
              row.transfer.side === "outgoing"
                ? "transactions.transferTo"
                : "transactions.transferFrom",
              { account: row.transfer.account },
            )}
          </Marked>
        ) : row.lines.length > 0 ? (
          <Marked sign={<Split aria-hidden size={14} className="shrink-0 rotate-180" />}>
            {t("transactions.split", { count: row.lines.length })}
          </Marked>
        ) : (
          <Category label={row.category} />
        )}
      </td>
      {!narrow && <td className="truncate text-muted">{row.paymentMethod}</td>}
      <DebitCredit amount={row.amount} className="font-medium" />
      <td>
        <span className="flex items-center gap-1.5 text-small text-muted">
          <span className={row.status === "entered" ? "" : "text-text"}>
            <StatusSign status={row.status} />
          </span>
          {t(statusLabel(row.status))}
        </span>
      </td>
      <td className="text-right font-semibold">
        <Amount amount={row.balance} kind="balance" />
      </td>
    </tr>
  );
});

/** A transfer or a split transaction, in place of a category: its sign, then its text. */
function Marked({ sign, children }: { sign: ReactNode; children: string }) {
  return (
    <span className="flex min-w-0 items-center gap-1.5">
      {sign}
      <span className="truncate">{children}</span>
    </span>
  );
}

/** A category's last two levels: its group lighter, then its name ("Alimentation › Courses"). */
function Category({ label }: { label: string }) {
  const cut = label.lastIndexOf(" › ");
  if (cut < 0) return <span className="text-text">{label}</span>;
  return (
    <>
      {label.slice(0, cut + 3)}
      <span className="text-text">{label.slice(cut + 3)}</span>
    </>
  );
}
