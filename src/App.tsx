import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId } from "./bindings";
import { AccountsView } from "./features/accounts/AccountsView";
import { CategoriesView } from "./features/categories/CategoriesView";
import { ImportEntry } from "./features/import/ImportEntry";
import { PayeesView } from "./features/payees/PayeesView";
import { useChanges } from "./features/shared/useChanges";
import { KeyboardHelp } from "./features/shell/KeyboardHelp";
import { Navigation, type ViewId } from "./features/shell/Navigation";
import { NewerVersion } from "./features/shell/NewerVersion";
import { useAppInfo } from "./features/shell/useAppInfo";
import { TransactionsView } from "./features/transactions/TransactionsView";

/**
 * The view shown: one of the navigation's, `accounts` with the account the owner came back
 * from (ACV-510), or an account's `transactions` (TRV-010).
 */
type Shown =
  | { view: ViewId; cameFrom?: AccountId }
  | { view: "transactions"; accountId: AccountId };

/**
 * The view `shell`: the window's frame and its navigation (SHV-200); it opens on `accounts`
 * (ACV-010). The view `transactions` marks Accounts in the navigation.
 */
export function App() {
  const { t } = useTranslation();
  const { info, failed } = useAppInfo();
  const [shown, setShown] = useState<Shown>({ view: "accounts" });
  // SHV-200: on the view already shown, the navigation changes nothing; from an account's
  // transactions, Accounts shows the view `accounts` as it opens (TRV-030).
  const show = useCallback(
    (view: ViewId) => setShown((was) => (was.view === view ? was : { view })),
    [],
  );
  // ADR-002: one listener marks stale what the core's changes touch, for every view.
  useChanges();

  // #115: the window never scrolls; its one row is the window's height, and a view taller
  // than it scrolls inside `main`, the navigation staying in place.
  return (
    <div className="grid h-screen grid-cols-[240px_1fr] grid-rows-[minmax(0,1fr)] bg-surface text-text">
      <aside className="flex min-h-0 flex-col overflow-y-auto border-r border-line bg-bg px-2 py-3.5">
        <p className="px-2 pb-3 text-[15px] font-bold">{t("app.title")}</p>
        <Navigation shown={shown.view === "transactions" ? "accounts" : shown.view} onShow={show} />
        <div className="mt-auto flex flex-col gap-2 px-2 text-xs text-muted">
          <ImportEntry />
          <KeyboardHelp />
          {info && <p className="font-mono">{t("app.version", { version: info.version })}</p>}
          {failed && (
            <p role="alert" className="text-negative">
              {t("app.versionUnavailable")}
            </p>
          )}
          <NewerVersion />
        </div>
      </aside>
      <main className="flex min-h-0 flex-col">
        {shown.view === "accounts" && (
          <AccountsView
            cameFrom={shown.cameFrom}
            onOpen={(accountId) => setShown({ view: "transactions", accountId })}
          />
        )}
        {shown.view === "transactions" && (
          <TransactionsView
            accountId={shown.accountId}
            onBack={() => setShown({ view: "accounts", cameFrom: shown.accountId })}
          />
        )}
        {shown.view === "categories" && <CategoriesView />}
        {shown.view === "payees" && <PayeesView />}
      </main>
    </div>
  );
}
