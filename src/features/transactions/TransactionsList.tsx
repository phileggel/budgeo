import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Amount } from "../../ui/Amount";
import { useDialogOpen } from "../../ui/Dialog";
import { StatusBadge } from "../../ui/StatusBadge";
import { nextSelection } from "../shared/lists";
import {
  dateFormatter,
  type Sort,
  type SortColumn,
  statusLabel,
  type TransactionRow,
} from "./presenter";

/** Every row's height, in pixels: the design system's row (`h-row`, `--spacing-row`). */
const ROW = 28;
/** Rows drawn beyond each edge of the list's height, so that a scroll shows no gap. */
const OVERSCAN = 10;
/** Rows drawn while the list's height is not known (a test environment has no layout). */
const UNMEASURED = 30;

/** The columns, shared by the heading row and every transaction (TRV-010). */
const COLUMNS =
  "grid grid-cols-[96px_minmax(0,1fr)_minmax(0,1.2fr)_104px_104px_92px_104px] items-center gap-x-4 px-5";

/** The headings, each with the column it sorts by (TRV-190); the balance sorts by none. */
const HEADINGS: { label: string; column: SortColumn | null; right?: boolean }[] = [
  { label: "transactions.columnDate", column: "date" },
  { label: "transactions.columnPayee", column: "payee" },
  { label: "transactions.columnCategory", column: "category" },
  { label: "transactions.columnPaymentMethod", column: "payment_method" },
  { label: "transactions.columnAmount", column: "amount", right: true },
  { label: "transactions.columnStatus", column: "status" },
  { label: "transactions.columnBalance", column: null, right: true },
];

/**
 * The transactions shown, in the order given, the last one in transaction order selected and
 * shown when none is (TRV-040, TRV-210). A heading's click sorts by its column (TRV-130). Only
 * the rows in view are drawn, so that 10,000 transactions open and move as fast as a few
 * (TRV-060, TRV-070); the heights of the rows not drawn are the list's only inline styles.
 */
export function TransactionsList({
  rows,
  sort,
  onSort,
}: {
  rows: TransactionRow[];
  sort: Sort;
  onSort: (column: SortColumn) => void;
}) {
  const { t, i18n } = useTranslation();
  const dialogOpen = useDialogOpen();
  const scroller = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const shownTop = useRef(0);
  const [height, setHeight] = useState(0);
  const [selected, setSelected] = useState<string | null>(null);
  const formatDate = useMemo(() => dateFormatter(i18n.language), [i18n.language]);

  const ids = useMemo(() => rows.map((row) => row.id), [rows]);
  const indexOf = useMemo(() => new Map(ids.map((id, index) => [id, index])), [ids]);
  const previous = useRef<string[]>(ids);

  // TRV-040, TRV-210: with none selected, the last shown in transaction order, whatever the
  // sort; UXC-100 when the selected one stops being shown.
  let effective = selected;
  if (effective === null || !indexOf.has(effective)) {
    effective =
      selected === null ? lastInOrder(rows) : nextSelection(previous.current, ids, selected);
  }
  useEffect(() => {
    previous.current = ids;
    if (effective !== selected) setSelected(effective);
  }, [ids, effective, selected]);
  const index = effective === null ? -1 : (indexOf.get(effective) ?? -1);

  // The list's height, as the window's size changes.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element) return;
    const measure = () => setHeight(element.clientHeight);
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const view = height || UNMEASURED * ROW;
  const scrollTo = useCallback((next: number) => {
    shownTop.current = next;
    setTop(next);
    if (scroller.current) scroller.current.scrollTop = next;
  }, []);

  // The selection is shown (TRV-040, TRV-070): the list scrolls as little as it takes, below
  // the heading row that stays at its top.
  useLayoutEffect(() => {
    if (index < 0) return;
    const rowTop = index * ROW;
    if (rowTop < shownTop.current) scrollTo(rowTop);
    else if (rowTop + 2 * ROW > shownTop.current + view) scrollTo(rowTop + 2 * ROW - view);
  }, [index, view, scrollTo]);

  // UXC-080: Up and Down move the selection, and stop at the first and the last.
  useEffect(() => {
    if (dialogOpen) return;
    function onKey(event: KeyboardEvent) {
      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
      event.preventDefault();
      const next =
        event.key === "ArrowUp" ? Math.max(0, index - 1) : Math.min(ids.length - 1, index + 1);
      if (ids[next]) setSelected(ids[next]);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, index, ids]);

  const first = Math.max(0, Math.floor(top / ROW) - OVERSCAN);
  const last = Math.min(rows.length, Math.ceil((top + view) / ROW) + OVERSCAN);
  const select = useCallback((id: string) => setSelected(id), []);

  return (
    <div
      id="transactions-list"
      ref={scroller}
      // The focus comes back here from a filter (TRV-110).
      tabIndex={-1}
      onScroll={(event) => {
        shownTop.current = event.currentTarget.scrollTop;
        setTop(shownTop.current);
      }}
      className="min-h-0 flex-1 overflow-y-auto outline-none select-none"
    >
      {/* Each row a grid of fixed height, not a table's row, so that every row is ROW high. */}
      {/* A grid, not a plain table: its rows are selected, and say so (aria-selected, #98). */}
      <table
        // biome-ignore lint/a11y/noNoninteractiveElementToInteractiveRole: a row is selected in it
        role="grid"
        aria-label={t("transactions.title")}
        aria-rowcount={rows.length + 1}
        className="block"
      >
        <thead className="sticky top-0 z-10 block bg-surface">
          <tr
            aria-rowindex={1}
            className={`${COLUMNS} h-row border-b border-line-strong text-left text-small font-semibold tracking-wider text-muted uppercase`}
          >
            {HEADINGS.map(({ label, column, right }) => {
              const sorted = column !== null && sort.column === column;
              return (
                <th
                  key={label}
                  aria-sort={sorted ? (sort.descending ? "descending" : "ascending") : undefined}
                  className={right ? "text-right" : ""}
                >
                  {column === null ? (
                    t(label)
                  ) : (
                    <button
                      id={`transactions-sort-${column}`}
                      type="button"
                      onClick={() => onSort(column)}
                      className={`uppercase tracking-wider hover:text-text ${sorted ? "text-text" : ""}`}
                    >
                      {t(label)}
                      {sorted && (
                        <span aria-hidden className="ml-1 text-accent">
                          {sort.descending ? "▼" : "▲"}
                        </span>
                      )}
                    </button>
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody className="block">
          {/* The rows not drawn, above and below, keep their place. */}
          {first > 0 && <tr aria-hidden className="block" style={{ height: first * ROW }} />}
          {rows.slice(first, last).map((row, offset) => (
            <TransactionLine
              key={row.id}
              row={row}
              position={first + offset + 2}
              selected={first + offset === index}
              formatDate={formatDate}
              onSelect={select}
            />
          ))}
          {last < rows.length && (
            <tr aria-hidden className="block" style={{ height: (rows.length - last) * ROW }} />
          )}
        </tbody>
      </table>
    </div>
  );
}

/** One transaction of the list (TRV-010); a click selects it (UXC-360). */
const TransactionLine = memo(function TransactionLine({
  row,
  position,
  selected,
  formatDate,
  onSelect,
}: {
  row: TransactionRow;
  position: number;
  selected: boolean;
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
      className={`${COLUMNS} h-row border-b border-line ${selected ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : "hover:bg-surface-2"}`}
    >
      <td className="font-mono tabular-nums">{formatDate(row.date)}</td>
      <td className="truncate">{row.payee}</td>
      <td className="truncate text-muted">{row.category}</td>
      <td className="truncate text-muted">{row.paymentMethod}</td>
      <td className="text-right">
        <Amount cents={row.amount} kind="flow" />
      </td>
      <td>{status && <StatusBadge>{t(status)}</StatusBadge>}</td>
      <td className="text-right">
        <Amount cents={row.balance} kind="balance" />
      </td>
    </tr>
  );
});

/** The last row in transaction order (TRX-040), whatever the order shown; none when empty. */
function lastInOrder(rows: TransactionRow[]): string | null {
  let last: TransactionRow | undefined;
  for (const row of rows) if (!last || row.order > last.order) last = row;
  return last?.id ?? null;
}
