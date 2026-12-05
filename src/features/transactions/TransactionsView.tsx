import { type ReactNode, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { useDialogOpen } from "../../ui/Dialog";
import { useShortcuts } from "../../ui/shortcuts";
import { FilterBar } from "./FilterBar";
import {
  nextSort,
  readFilters,
  SORT_COLUMNS,
  START_FILTERS,
  START_SORT,
  shownRows,
} from "./presenter";
import { TransactionsList } from "./TransactionsList";
import { useTransactions } from "./useTransactions";

/**
 * The view `transactions` (TRV): an account's transactions with their running balance, from
 * loading to the list, filtered and sorted for the time the view shows them (TRV-090 to
 * TRV-230): the filters and the sort change nothing in the core, and start again each time the
 * view opens (TRV-140, TRV-150). Escape, or "‹ Accounts", goes back to the view `accounts`
 * (TRV-020).
 */
export function TransactionsView({
  accountId,
  onBack,
}: {
  accountId: AccountId;
  onBack: () => void;
}) {
  const { t, i18n } = useTranslation();
  const { heading, state, reload } = useTransactions(accountId);
  const [filters, setFilters] = useState(START_FILTERS);
  const [sort, setSort] = useState(START_SORT);
  const read = useMemo(() => readFilters(filters), [filters]);
  const all = state.status === "ready" ? state.rows : null;
  const rows = useMemo(
    () => (all ? shownRows(all, filters, sort, i18n.language) : []),
    [all, filters, sort, i18n.language],
  );
  const dialogOpen = useDialogOpen();
  const [retrying, setRetrying] = useState(false);
  const retry = async () => {
    setRetrying(true);
    await reload();
    setRetrying(false);
  };

  // TRV-020: Escape goes back, in every state; an Escape a dialog took is not the view's.
  useEffect(() => {
    if (dialogOpen) return;
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      onBack();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, onBack]);

  // The balances show with the list, as the mock shows them.
  const list = state.status === "ready" && !retrying && state.rows.length > 0 ? state : null;
  const clear = () => setFilters(START_FILTERS);
  const leave = () => document.getElementById("transactions-list")?.focus();

  // TRV-090, TRV-120, TRV-130: Ctrl+F, Ctrl+Shift+F and Alt+1 to Alt+6, while there is a list,
  // in it or in a filter (TRV-230).
  const listed = list !== null;
  useEffect(() => {
    if (dialogOpen || !listed) return;
    function onKey(event: KeyboardEvent) {
      if (event.defaultPrevented) return;
      const key = event.key.toLowerCase();
      if (event.ctrlKey && !event.altKey && key === "f") {
        event.preventDefault();
        if (event.shiftKey) setFilters(START_FILTERS);
        else document.getElementById("transactions-filter-from")?.focus();
        return;
      }
      const digit = /^(?:Digit|Numpad)([1-6])$/.exec(event.code)?.[1] ?? /^[1-6]$/.exec(key)?.[0];
      if (event.altKey && !event.ctrlKey && digit) {
        event.preventDefault();
        const column = SORT_COLUMNS[Number(digit) - 1];
        setSort((was) => nextSort(was, column));
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, listed]);
  // KSV-030: the view's keys in the order of its spec, then the conventions' that act here.
  useShortcuts({
    title: t("transactions.title"),
    keys: [
      { keys: [t("conventions.keyEscape")], label: t("transactions.back") },
      ...(list
        ? [
            { keys: [t("conventions.keyCtrl"), "F"], label: t("transactions.shortcutFilter") },
            {
              keys: [t("conventions.keyCtrl"), t("conventions.keyShift"), "F"],
              label: t("transactions.clearFilters"),
            },
            { keys: [t("conventions.keyAlt"), "1…6"], label: t("transactions.shortcutSort") },
          ]
        : []),
    ],
    shared: list ? [{ keys: ["↑", "↓"], label: t("transactions.shortcutSelect") }] : [],
  });

  let body: ReactNode;
  if (state.status === "loading" || retrying) {
    body = (
      <Middle>
        <p className="text-muted">{t("conventions.loading")}</p>
      </Middle>
    );
  } else if (state.status === "failed") {
    body = (
      <Middle>
        <p className="mb-3 font-semibold">{t("conventions.loadFailed")}</p>
        <Button id="transactions-retry" variant="primary" onClick={() => void retry()}>
          {t("conventions.tryAgain")}
        </Button>
      </Middle>
    );
  } else if (state.rows.length === 0) {
    body = (
      <Middle>
        <p className="text-muted">{t("transactions.empty")}</p>
      </Middle>
    );
  } else {
    body = (
      <>
        <FilterBar
          filters={filters}
          problems={read.problems}
          set={read.set}
          shown={rows.length}
          count={state.rows.length}
          onChange={setFilters}
          onClear={clear}
          onLeave={leave}
        />
        {rows.length > 0 ? (
          <TransactionsList
            rows={rows}
            sort={sort}
            onSort={(column) => setSort((was) => nextSort(was, column))}
          />
        ) : (
          // TRV-180: no transaction the filters admit.
          <Middle>
            <p className="mb-3 text-muted">{t("transactions.noMatch")}</p>
            <Button id="transactions-clear-filters-empty" variant="primary" onClick={clear}>
              {t("transactions.clearFilters")}
            </Button>
          </Middle>
        )}
      </>
    );
  }

  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-end justify-between border-b border-line px-5 pt-3 pb-3">
        <div className="min-w-0">
          <p className="text-small text-muted">
            <button
              id="transactions-back"
              type="button"
              onClick={onBack}
              className="text-accent hover:underline"
            >
              <span aria-hidden>‹ </span>
              {t("transactions.back")}
            </button>
            {heading && <span> · {heading.group}</span>}
          </p>
          {/* Never empty: the view's name until the account's is read (#98). */}
          <h1 className="truncate text-xl font-semibold">
            {heading?.name ?? t("transactions.title")}
          </h1>
        </div>
        {list && (
          <div className="flex gap-7 text-right">
            <div>
              <div className="text-small text-muted">{t("transactions.bankBalance")}</div>
              <div id="transactions-bank-balance" className="text-[17px] font-semibold">
                <Amount cents={list.bankBalance} kind="balance" />
              </div>
            </div>
            <div>
              <div className="text-small text-muted">{t("transactions.realBalance")}</div>
              <div id="transactions-real-balance" className="text-[17px] font-semibold">
                <Amount cents={list.realBalance} kind="balance" />
              </div>
            </div>
          </div>
        )}
      </header>
      {body}
    </section>
  );
}

/** One message in the middle of the view: loading, empty or failed. */
function Middle({ children }: { children: ReactNode }) {
  return (
    <div className="grid flex-1 place-items-center text-center">
      <div>{children}</div>
    </div>
  );
}
