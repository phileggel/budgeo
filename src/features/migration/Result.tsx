import { useTranslation } from "react-i18next";
import type { MigrationResult } from "../../bindings";
import { refusalMessage, refusalPlace, summaryLines } from "./presenter";

/**
 * IMV-100, IMV-110: what the migration brought, the transfers it linked and the moves it left
 * plain, and each refusal with its reason.
 */
export function Result({ result }: { result: MigrationResult }) {
  const { t } = useTranslation();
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
        {result.transfers_created > 0 && (
          <p>{t("migration.transfersLinked", { count: result.transfers_created })}</p>
        )}
        {result.moves_left_plain > 0 && (
          <p>{t("migration.movesLeftPlain", { count: result.moves_left_plain })}</p>
        )}
      </div>
      {result.refused.length > 0 && (
        <div>
          <p className="mb-1 font-semibold text-negative">
            {t("migration.refusedCount", { count: result.refused.length })}
          </p>
          <ul className="rounded-ui bg-surface-2 py-1">
            {result.refused.map((refusal, index) => (
              <li
                // The same name can be refused twice (an export, then its account).
                // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
                key={index}
                id={`migration-refusal-${index}`}
                className="flex justify-between gap-4 px-3 py-1.5"
              >
                {/* IMV-160: an item with an empty name is shown by its line. */}
                <span className="font-medium">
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
