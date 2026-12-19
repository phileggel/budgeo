import { useTranslation } from "react-i18next";
import type { Holdings, MigrationPreview } from "../../bindings";
import { Checkbox } from "../../ui/Checkbox";
import { Refusals } from "./Refusals";

/** The states `review` and `review-erase`: what Budgeo will receive, and lose (IMP-014). */
export function ReviewStep({
  preview,
  erase,
  onErase,
}: {
  preview: MigrationPreview;
  erase: boolean;
  onErase: (erase: boolean) => void;
}) {
  const { t } = useTranslation();
  const { result, accounts, holdings } = preview;
  const received = [
    { what: "migration.accounts", count: result.accounts_created },
    { what: "migration.investmentsAmong", count: result.investments.length, among: true },
    { what: "migration.accountGroups", count: result.account_groups },
    { what: "migration.categories", count: result.categories_created },
    { what: "migration.payees", count: result.payees_created },
    { what: "migration.transactions", count: result.transactions_created },
    { what: "migration.transfersBetween", count: result.transfers_created },
  ];
  return (
    <>
      <div className="grid grid-cols-2 gap-4">
        <section aria-labelledby="migration-receives">
          <p id="migration-receives" className="mb-1 font-semibold">
            {t("migration.receives")}
          </p>
          <dl className="rounded-ui bg-surface-2 px-3 py-1">
            {received.map(({ what, count, among }) => (
              <div
                key={what}
                className={`flex justify-between py-1 ${among ? "pl-3 text-muted" : ""}`}
              >
                <dt>{t(what)}</dt>
                <dd className="m-0 font-semibold tabular-nums">
                  {t("migration.number", { count })}
                </dd>
              </div>
            ))}
          </dl>
        </section>
        <section aria-labelledby="migration-by-account">
          <p id="migration-by-account" className="mb-1 font-semibold">
            {t("migration.byAccount")}
          </p>
          <dl className="max-h-[204px] overflow-y-auto rounded-ui bg-surface-2 px-3 py-1">
            {accounts.map(({ account_name, transaction_count }) => (
              <div key={account_name} className="flex justify-between gap-3 py-1">
                <dt className="truncate" title={account_name}>
                  {account_name}
                </dt>
                <dd className="m-0 tabular-nums">
                  {t("migration.number", { count: transaction_count })}
                </dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
      <Refusals refused={result.refused} heading="migration.willNotBeMigrated" />
      {holdings && <Erase holdings={holdings} erase={erase} onErase={onErase} />}
    </>
  );
}

/** IMV-470: what Budgeo holds and the migration erases, with the box that confirms it. */
function Erase({
  holdings,
  erase,
  onErase,
}: {
  holdings: Holdings;
  erase: boolean;
  onErase: (erase: boolean) => void;
}) {
  const { t } = useTranslation();
  const accounts = t("migration.heldAccounts", { count: holdings.account_count });
  const key = holdings.account_count === 1 ? "migration.heldInIt" : "migration.heldInThem";
  return (
    <div id="migration-erase" className="rounded-ui border border-negative px-3 py-2.5">
      <p className="font-semibold text-negative">{t("migration.notEmpty")}</p>
      <p className="mt-0.5 mb-2">
        {holdings.transaction_count > 0
          ? t("migration.erasedWithTransactions", {
              accounts,
              transactions: t(key, { count: holdings.transaction_count }),
            })
          : t("migration.erased", { accounts })}
      </p>
      <Checkbox
        id="migration-erase-confirmed"
        label={t("migration.erase")}
        checked={erase}
        autoFocus
        onChange={({ target }) => onErase(target.checked)}
      />
    </div>
  );
}
