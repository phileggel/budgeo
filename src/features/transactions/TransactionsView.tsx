import { ChevronLeft } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId, AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Band } from "../../ui/Band";
import { Button } from "../../ui/Button";
import { useDialogOpen } from "../../ui/Dialog";
import { dateFormatter } from "../../ui/dates";
import { PlainButton } from "../../ui/PlainButton";
import { useShortcuts } from "../../ui/shortcuts";
import { useElementSize } from "../../ui/useElementSize";
import { FilterBar } from "./FilterBar";
import { readFilters, START_FILTERS } from "./filters";
import { InvestmentSummary } from "./InvestmentSummary";
import {
  NARROW_WIDTH,
  nextSort,
  SORT_COLUMNS,
  START_SORT,
  shownRows,
  valueLabel,
} from "./presenter";
import { TransactionsList } from "./TransactionsList";
import { useTransactions } from "./useTransactions";

/**
 * The view `transactions` (TRV): an account's transactions with their running balance, from
 * loading to the list, filtered and sorted for the time the view shows them (TRV-090 to
 * TRV-230): the filters and the sort change nothing in the core, and start again each time the
 * view opens (TRV-140, TRV-150). Escape, or "‹ Accounts", goes back to the view `accounts`
 * (TRV-020). `onValue` opens the value dialog of an investment account (TRV-330).
 */
export function TransactionsView({
  accountId,
  onBack,
  onValue,
}: {
  accountId: AccountId;
  onBack: () => void;
  onValue: (account: AccountOverview) => void;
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
  // TRV-290, TRV-300, TRV-310: the list is as wide as the view; 0 until measured.
  const section = useRef<HTMLElement>(null);
  const { width } = useElementSize(section);
  const narrow = width > 0 && width < NARROW_WIDTH;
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
  // TRV-360: an investment account's amounts and their action show in every state it is read in.
  const investment =
    state.status === "ready" && !retrying && heading?.account.account_type === "investment"
      ? heading.account
      : null;
  const clear = () => setFilters(START_FILTERS);
  const leave = () => document.getElementById("transactions-list")?.focus();

  // TRV-090, TRV-120, TRV-130: Ctrl+F, Ctrl+Shift+F and Alt+1 to Alt+7, while there is a list,
  // in it or in a filter (TRV-230); Alt+4 does nothing in a narrow list (TRV-290).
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
      const digit = /^(?:Digit|Numpad)([1-7])$/.exec(event.code)?.[1] ?? /^[1-7]$/.exec(key)?.[0];
      if (event.altKey && !event.ctrlKey && digit) {
        event.preventDefault();
        const column = SORT_COLUMNS[Number(digit) - 1];
        if (narrow && column === "payment_method") return;
        setSort((was) => nextSort(was, column));
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, listed, narrow]);
  // TRV-330: Ctrl+U, from a filter too (TRV-230).
  useEffect(() => {
    if (dialogOpen || !investment) return;
    const account = investment;
    function onKey(event: KeyboardEvent) {
      if (event.defaultPrevented || !event.ctrlKey || event.altKey) return;
      if (event.key.toLowerCase() !== "u") return;
      event.preventDefault();
      onValue(account);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, investment, onValue]);
  // KSV-030: the view's keys in the order of its spec, then the common frontend spec's that act here.
  useShortcuts({
    title: t("transactions.title"),
    keys: [
      { keys: [t("common.keyEscape")], label: t("transactions.back") },
      ...(list
        ? [
            { keys: [t("common.keyCtrl"), "F"], label: t("transactions.shortcutFilter") },
            {
              keys: [t("common.keyCtrl"), t("common.keyShift"), "F"],
              label: t("transactions.clearFilters"),
            },
            { keys: [t("common.keyAlt"), "1…7"], label: t("transactions.shortcutSort") },
          ]
        : []),
      ...(investment
        ? [
            {
              keys: [t("common.keyCtrl"), "U"],
              label: t(
                investment.valuation ? "transactions.updateValue" : "transactions.typeValue",
              ),
            },
          ]
        : []),
    ],
    shared: list ? [{ keys: ["↑", "↓"], label: t("transactions.shortcutSelect") }] : [],
  });

  const value = investment && valueLabel(investment.valuation, dateFormatter(i18n.language));
  const balances = investment
    ? {
        bankLabel: t("transactions.paidIn"),
        bank: investment.bank_balance,
        realLabel: value ? t(value.key, value.values) : "",
        real: investment.real_balance,
      }
    : list && {
        bankLabel: t("transactions.bankBalance"),
        bank: list.bankBalance,
        realLabel: t("transactions.realBalance"),
        real: list.realBalance,
      };

  let body: ReactNode;
  if (state.status === "loading" || retrying) {
    body = (
      <Middle>
        <p className="text-muted">{t("common.loading")}</p>
      </Middle>
    );
  } else if (state.status === "failed") {
    body = (
      <Middle>
        <p className="mb-3 font-semibold">{t("common.loadFailed")}</p>
        <Button id="transactions-retry" variant="primary" onClick={() => void retry()}>
          {t("common.tryAgain")}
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
            narrow={narrow}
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
    <section ref={section} className="flex min-h-0 flex-1 flex-col">
      <Band
        above={
          <span className="flex items-center">
            <PlainButton
              id="transactions-back"
              type="button"
              onClick={onBack}
              className="inline-flex items-center gap-0.5 leading-none hover:text-on-band hover:underline"
            >
              <ChevronLeft aria-hidden size={14} />
              {t("transactions.back")}
            </PlainButton>
            {heading && <span>&nbsp;· {heading.group}</span>}
          </span>
        }
        // Never empty: the view's name until the account's is read (#98).
        title={heading?.name ?? t("transactions.title")}
        balances={
          balances
            ? [
                {
                  label: balances.bankLabel,
                  amount: (
                    <span id="transactions-bank-balance">
                      <Amount amount={balances.bank} kind="balance" />
                    </span>
                  ),
                },
                {
                  label: balances.realLabel,
                  amount: (
                    <span id="transactions-real-balance">
                      <Amount amount={balances.real} kind="balance" />
                    </span>
                  ),
                  main: true,
                },
              ]
            : []
        }
      />
      {investment && (
        <InvestmentSummary
          valuation={investment.valuation ?? null}
          onValue={() => onValue(investment)}
        />
      )}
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
