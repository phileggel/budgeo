import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { ImportResult } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { dateFormatter } from "../../ui/dates";
import {
  notLinkedInOrder,
  refusalMessage,
  refusalPlace,
  replacedParts,
  summaryLines,
} from "./presenter";

/**
 * IMV-100, IMV-180, IMV-190, IMV-170 or IMV-260, IMV-200, IMV-110: what the import brought,
 * the transfers it linked and those with no other side, the accounts whose transactions were
 * already there and those replaced, the transfers not linked, and each refusal with its reason.
 */
export function Result({ result }: { result: ImportResult }) {
  const { t, i18n } = useTranslation();
  const formatDate = useMemo(() => dateFormatter(i18n.language), [i18n.language]);
  const notLinked = useMemo(
    () => notLinkedInOrder(result.not_linked, i18n.language),
    [result.not_linked, i18n.language],
  );
  const replaced = replacedParts(result);
  return (
    <div className="flex flex-col gap-3">
      <div>
        {summaryLines(result).map(([line, parts]) => (
          <p key={line}>
            {t(
              line,
              Object.fromEntries(
                Object.entries(parts).map(([part, [key, count]]) => [part, t(key, { count })]),
              ),
            )}
          </p>
        ))}
        {result.transfers_linked > 0 && (
          <p>{t("import.transfersLinked", { count: result.transfers_linked })}</p>
        )}
        {result.transactions_with_no_other_side > 0 && (
          <p>{t("import.noOtherSide", { count: result.transactions_with_no_other_side })}</p>
        )}
        {replaced ? (
          <p>
            {t(
              "import.hadTransactions",
              Object.fromEntries(
                Object.entries(replaced).map(([part, [key, count]]) => [part, t(key, { count })]),
              ),
            )}
          </p>
        ) : (
          result.accounts_with_transactions_already_there > 0 && (
            <p>
              {t("import.transactionsAlreadyThere", {
                count: result.accounts_with_transactions_already_there,
              })}
            </p>
          )
        )}
      </div>
      {notLinked.length > 0 && (
        <div>
          <p className="mb-1 font-semibold">
            {t("import.notLinkedCount", { count: notLinked.length })}
          </p>
          <ul className="rounded-ui border border-line-strong bg-bg">
            {notLinked.map((transaction, index) => (
              <li
                // Two transfers can share an account, a date and an amount.
                // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
                key={index}
                id={`import-not-linked-${index}`}
                className="flex justify-between gap-4 border-b border-line px-2.5 py-1.5 last:border-b-0"
              >
                <span className="whitespace-nowrap">
                  {transaction.account_name} ·{" "}
                  <span className="font-mono">{formatDate(transaction.transaction_date)}</span> ·{" "}
                  <Amount amount={transaction.amount} kind="flow" />
                </span>
                <span className="text-right text-muted">
                  {t("import.candidates", { count: transaction.candidates })}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {result.refused.length > 0 && (
        <div>
          <p className="mb-1 font-semibold text-negative">
            {t("import.refusedCount", { count: result.refused.length })}
          </p>
          <ul className="rounded-ui border border-line-strong bg-bg">
            {result.refused.map((refusal, index) => (
              <li
                // The same name can be refused twice (an export, then its account).
                // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
                key={index}
                id={`import-refusal-${index}`}
                className="flex justify-between gap-4 border-b border-line px-2.5 py-1.5 last:border-b-0"
              >
                {/* IMV-160: an item with an empty name is shown by its line. */}
                <span className="font-mono">
                  {refusal.at ? t(...refusalPlace(refusal.at)) : refusal.what}
                </span>
                <span className="text-muted">{t(...refusalMessage(refusal.reason))}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
