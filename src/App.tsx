import { useState } from "react";
import { useTranslation } from "react-i18next";
import { AccountsView } from "./features/accounts/AccountsView";
import { CategoriesView } from "./features/categories/CategoriesView";
import { ImportEntry } from "./features/import/ImportEntry";
import { PayeesView } from "./features/payees/PayeesView";
import { useChanges } from "./features/shared/useChanges";
import { KeyboardHelp } from "./features/shell/KeyboardHelp";
import { Navigation, type ViewId } from "./features/shell/Navigation";
import { NewerVersion } from "./features/shell/NewerVersion";
import { useAppInfo } from "./features/shell/useAppInfo";

/**
 * The view `shell`: the window's frame and its navigation (SHV-200); it opens on `accounts`
 * (ACV-010).
 */
export function App() {
  const { t } = useTranslation();
  const { info, failed } = useAppInfo();
  const [view, setView] = useState<ViewId>("accounts");
  // ADR-002: one listener marks stale what the core's changes touch, for every view.
  useChanges();

  return (
    <div className="grid h-screen grid-cols-[240px_1fr] bg-surface text-text">
      <aside className="flex flex-col border-r border-line bg-bg px-2 py-3.5">
        <p className="px-2 pb-3 text-[15px] font-bold">{t("app.title")}</p>
        <Navigation shown={view} onShow={setView} />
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
        {view === "accounts" && <AccountsView />}
        {view === "categories" && <CategoriesView />}
        {view === "payees" && <PayeesView />}
      </main>
    </div>
  );
}
