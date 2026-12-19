import { useTranslation } from "react-i18next";
import type { MigrationResult } from "../../bindings";
import { summaryLines } from "./presenter";
import { Refusals } from "./Refusals";

/** The state `done`: what the migration brought and refused (IMV-100, IMV-110, IMV-480). */
export function Done({ result }: { result: MigrationResult }) {
  const { t } = useTranslation();
  return (
    <>
      <p className="font-semibold">{t("migration.done")}</p>
      <div>
        {summaryLines(result).map(([line, parts], index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
          <p key={index}>
            {t(
              line,
              Object.fromEntries(
                Object.entries(parts).map(([part, counted]) => [
                  part,
                  counted ? t(counted[0], { count: counted[1] }) : "",
                ]),
              ),
            )}
          </p>
        ))}
      </div>
      {result.investments.length > 0 && (
        <p>{t("migration.typeValues", { names: result.investments.join(", ") })}</p>
      )}
      <Refusals refused={result.refused} heading="migration.refusedCount" />
    </>
  );
}
