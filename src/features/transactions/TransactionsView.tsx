import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { useDialogOpen } from "../../ui/Dialog";
import { useShortcuts } from "../../ui/shortcuts";
import { TransactionsList } from "./TransactionsList";
import { useTransactions } from "./useTransactions";

/**
 * The view `transactions` (TRV): an account's transactions with their running balance, from
 * loading to the list. Escape, or "‹ Accounts", goes back to the view `accounts` (TRV-020).
 */
export function TransactionsView({
  accountId,
  onBack,
}: {
  accountId: AccountId;
  onBack: () => void;
}) {
  const { t } = useTranslation();
  const { heading, state, reload } = useTransactions(accountId);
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
  // KSV-030: the view's keys in the order of its spec, then the conventions' that act here.
  useShortcuts({
    title: t("transactions.title"),
    keys: [{ keys: [t("conventions.keyEscape")], label: t("transactions.back") }],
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
    body = <TransactionsList rows={state.rows} />;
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
          <h1 className="truncate text-xl font-semibold">{heading?.name}</h1>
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
