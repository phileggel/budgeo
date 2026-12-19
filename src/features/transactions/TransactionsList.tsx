import { ArrowDown, ArrowUp } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDialogOpen } from "../../ui/Dialog";
import { dateFormatter } from "../../ui/dates";
import { nextSelection } from "../../ui/lists";
import { PlainButton } from "../../ui/PlainButton";
import { useElementSize } from "../../ui/useElementSize";
import { COLUMNS, NARROW_COLUMNS } from "./columns";
import type { Sort, SortColumn, SplitLine, TransactionRow } from "./presenter";
import { SplitLineRow } from "./SplitLineRow";
import { TransactionLine } from "./TransactionLine";

/** Every row's height, in pixels: the design system's row (`h-row`, `--spacing-row`). */
const ROW = 32;
/** Rows drawn beyond each edge of the list's height, so that a scroll shows no gap. */
const OVERSCAN = 10;
/** Rows drawn while the list's height is not known (a test environment has no layout). */
const UNMEASURED = 30;

/** The headings, each with the column it sorts by (TRV-190); the balance sorts by none. */
const HEADINGS: { label: string; column: SortColumn | null; right?: boolean }[] = [
  { label: "transactions.columnDate", column: "date" },
  { label: "transactions.columnPayee", column: "payee" },
  { label: "transactions.columnCategory", column: "category" },
  { label: "transactions.columnPaymentMethod", column: "payment_method" },
  { label: "transactions.columnDebit", column: "debit", right: true },
  { label: "transactions.columnCredit", column: "credit", right: true },
  { label: "transactions.columnStatus", column: "status" },
  { label: "transactions.columnBalance", column: null, right: true },
];

/** A row of the list: a transaction, or one of a split transaction's lines under it (TRV-250). */
type Item = { row: TransactionRow; line?: SplitLine; lineIndex?: number };

/**
 * The transactions shown, in the order given, the last one in transaction order selected and
 * shown when none is (TRV-040, TRV-210). A split transaction's lines follow it and are not
 * items of the list (TRV-250, TRV-260). A heading's click sorts by its column (TRV-130). Only
 * the rows in view are drawn, so that 10,000 transactions open and move as fast as a few
 * (TRV-060, TRV-070); the heights of the rows not drawn are the list's only inline styles. A
 * narrow list leaves the payment method out (TRV-290).
 */
export function TransactionsList({
  rows,
  sort,
  onSort,
  narrow = false,
}: {
  rows: TransactionRow[];
  sort: Sort;
  onSort: (column: SortColumn) => void;
  narrow?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const dialogOpen = useDialogOpen();
  const scroller = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const shownTop = useRef(0);
  const [selected, setSelected] = useState<string | null>(null);
  const formatDate = useMemo(() => dateFormatter(i18n.language), [i18n.language]);

  const ids = useMemo(() => rows.map((row) => row.id), [rows]);
  // Every row drawn, each transaction followed by its lines, and where each transaction's is.
  const { items, starts } = useMemo(() => {
    const items: Item[] = [];
    const starts: number[] = [];
    for (const row of rows) {
      starts.push(items.length);
      items.push({ row });
      row.lines.forEach((line, lineIndex) => {
        items.push({ row, line, lineIndex });
      });
    }
    return { items, starts };
  }, [rows]);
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
  const { height } = useElementSize(scroller);

  const view = height || UNMEASURED * ROW;
  const scrollTo = useCallback((next: number) => {
    shownTop.current = next;
    setTop(next);
    if (scroller.current) scroller.current.scrollTop = next;
  }, []);

  // The selection is shown with its lines (TRV-040, TRV-070, TRV-260, UXC-085): the list scrolls
  // as little as it takes, below the heading row that stays at its top; a split transaction
  // taller than the list shows its own row first.
  const selectedLines = index < 0 ? 0 : (rows[index]?.lines.length ?? 0);
  const selectedStart = index < 0 ? -1 : starts[index];
  useLayoutEffect(() => {
    if (selectedStart < 0) return;
    const rowTop = selectedStart * ROW;
    const bottom = rowTop + (2 + selectedLines) * ROW;
    if (rowTop < shownTop.current) scrollTo(rowTop);
    else if (bottom > shownTop.current + view) scrollTo(Math.min(rowTop, bottom - view));
  }, [selectedStart, selectedLines, view, scrollTo]);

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
  const last = Math.min(items.length, Math.ceil((top + view) / ROW) + OVERSCAN);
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
        aria-rowcount={items.length + 1}
        className="block"
      >
        <thead className="sticky top-0 z-10 block bg-surface">
          <tr
            aria-rowindex={1}
            className={`${narrow ? NARROW_COLUMNS : COLUMNS} h-row border-b border-line text-left text-small font-medium text-muted`}
          >
            {HEADINGS.filter(({ column }) => !narrow || column !== "payment_method").map(
              ({ label, column, right }) => {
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
                      <PlainButton
                        id={`transactions-sort-${column}`}
                        type="button"
                        onClick={() => onSort(column)}
                        className={`inline-flex items-center gap-1 hover:text-text ${sorted ? "font-semibold text-text" : ""}`}
                      >
                        {t(label)}
                        {sorted &&
                          (sort.descending ? (
                            <ArrowDown aria-hidden size={13} className="text-accent" />
                          ) : (
                            <ArrowUp aria-hidden size={13} className="text-accent" />
                          ))}
                      </PlainButton>
                    )}
                  </th>
                );
              },
            )}
          </tr>
        </thead>
        <tbody className="block">
          {/* The rows not drawn, above and below, keep their place. */}
          {first > 0 && <tr aria-hidden className="block" style={{ height: first * ROW }} />}
          {items
            .slice(first, last)
            .map(({ row, line, lineIndex }, offset) =>
              line === undefined ? (
                <TransactionLine
                  key={row.id}
                  row={row}
                  position={first + offset + 2}
                  selected={row.id === effective}
                  narrow={narrow}
                  formatDate={formatDate}
                  onSelect={select}
                />
              ) : (
                <SplitLineRow
                  key={`${row.id}-${lineIndex}`}
                  id={row.id}
                  index={lineIndex ?? 0}
                  line={line}
                  position={first + offset + 2}
                  narrow={narrow}
                  onSelect={select}
                />
              ),
            )}
          {last < items.length && (
            <tr aria-hidden className="block" style={{ height: (items.length - last) * ROW }} />
          )}
        </tbody>
      </table>
    </div>
  );
}

/** The last row in transaction order (TRX-040), whatever the order shown; none when empty. */
function lastInOrder(rows: TransactionRow[]): string | null {
  let last: TransactionRow | undefined;
  for (const row of rows) if (!last || row.order > last.order) last = row;
  return last?.id ?? null;
}
