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
import { useNavigation } from "./features/shell/useNavigation";
import { TransactionsView } from "./features/transactions/TransactionsView";
import { KeyTip } from "./ui/KeyTip";

/**
 * The view shown: one of the navigation's, `accounts` with the account the owner came back
 * from (ACV-510), or an account's `transactions` (TRV-010).
 */
type Shown =
  | { view: ViewId; cameFrom?: AccountId }
  | { view: "transactions"; accountId: AccountId };

/** The look of « and », the navigation's fold buttons (SHV-230, SHV-240). */
const FOLD_BUTTON = "rounded-ui px-1.5 text-[15px] text-muted hover:bg-surface-2 hover:text-text";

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
  // SHV-270: an update state holds the navigation open.
  const [updating, setUpdating] = useState(false);
  const navigation = useNavigation(updating);
  const folded = !navigation.open;
  const ctrlB = [t("conventions.keyCtrl"), "B"];
  // SHV-290: what Ctrl+B does there, or nothing while an update state holds it.
  const navigationKey = navigation.toggle
    ? t(folded ? "shell.openNavigation" : "shell.closeNavigation")
    : null;

  // #115: the window never scrolls; its one row is the window's height, and a view taller
  // than it scrolls inside `main`, the navigation staying in place. Closed, the navigation
  // is a rail and the view takes the width it frees (SHV-230).
  return (
    <div
      className={`grid h-screen ${folded ? "grid-cols-[44px_1fr]" : "grid-cols-[240px_1fr]"} grid-rows-[minmax(0,1fr)] bg-surface text-text`}
    >
      <aside
        className={`flex min-h-0 flex-col overflow-y-auto border-r border-line bg-bg py-3.5 ${folded ? "items-center" : "px-2"}`}
      >
        {folded ? (
          <KeyTip label={t("shell.openNavigation")} keys={ctrlB} className="flex">
            <button
              id="shell-navigation-open"
              type="button"
              aria-label={t("shell.openNavigation")}
              onClick={navigation.toggle ?? undefined}
              className={FOLD_BUTTON}
            >
              »
            </button>
          </KeyTip>
        ) : (
          <div className="flex items-center justify-between px-2 pb-3">
            <p className="text-[15px] font-bold">{t("app.title")}</p>
            {/* SHV-270: while an update state holds the navigation, « does nothing. */}
            <KeyTip label={t("shell.closeNavigation")} keys={ctrlB} className="flex">
              <button
                id="shell-navigation-close"
                type="button"
                aria-label={t("shell.closeNavigation")}
                disabled={!navigation.toggle}
                onClick={navigation.toggle ?? undefined}
                className={`${FOLD_BUTTON} disabled:opacity-40 disabled:hover:bg-transparent`}
              >
                «
              </button>
            </KeyTip>
          </div>
        )}
        <Navigation
          shown={shown.view === "transactions" ? "accounts" : shown.view}
          onShow={show}
          folded={folded}
        />
        <div className={`mt-auto flex flex-col gap-2 text-xs text-muted ${folded ? "" : "px-2"}`}>
          <ImportEntry folded={folded} />
          <KeyboardHelp folded={folded} navigationKey={navigationKey} />
          {!folded && info && (
            <p className="font-mono">{t("app.version", { version: info.version })}</p>
          )}
          {!folded && failed && (
            <p role="alert" className="text-negative">
              {t("app.versionUnavailable")}
            </p>
          )}
          <NewerVersion onUpdating={setUpdating} />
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
