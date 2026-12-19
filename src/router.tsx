import { useCallback, useState } from "react";
import type { AccountId, AccountOverview } from "./bindings";
import { AccountsView } from "./features/accounts/AccountsView";
import { ValueDialog } from "./features/accounts/ValueDialog";
import { CategoriesView } from "./features/categories/CategoriesView";
import { PayeesView } from "./features/payees/PayeesView";
import { TransactionsView } from "./features/transactions/TransactionsView";
import type { ViewId } from "./shell/Navigation";
import { Shell } from "./shell/Shell";

/**
 * The view shown: one of the navigation's, `accounts` with the account the owner came back
 * from (ACV-510), or an account's `transactions` (TRV-010).
 */
type Shown =
  { view: ViewId; cameFrom?: AccountId } | { view: "transactions"; accountId: AccountId };

/**
 * The view shown, in the shell, and the passage from one view to another (FE-4); it opens on
 * `accounts` (ACV-010).
 */
export function Router() {
  const [shown, setShown] = useState<Shown>({ view: "accounts" });
  // TRV-330: the value dialog of the view `accounts`, over an account's transactions (FE-3).
  const [valued, setValued] = useState<AccountOverview | null>(null);
  // SHV-200: on the view already shown, the navigation changes nothing; from an account's
  // transactions, Accounts shows the view `accounts` as it opens (TRV-030).
  const show = useCallback(
    (view: ViewId) => setShown((was) => (was.view === view ? was : { view })),
    [],
  );
  return (
    <Shell shown={shown.view === "transactions" ? "accounts" : shown.view} onShow={show}>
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
          onValue={setValued}
        />
      )}
      {valued && <ValueDialog account={valued} onClose={() => setValued(null)} />}
      {shown.view === "categories" && <CategoriesView />}
      {shown.view === "payees" && <PayeesView />}
    </Shell>
  );
}
