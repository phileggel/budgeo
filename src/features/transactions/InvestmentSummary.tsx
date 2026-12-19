import { Trans, useTranslation } from "react-i18next";
import type { ValuationOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { KeyTip } from "../../ui/KeyTip";

/**
 * What an investment account says above its transactions, in every state: how far its value is
 * from what was paid in, or that none is typed, and the action that types it (TRV-330 to
 * TRV-360).
 */
export function InvestmentSummary({
  valuation,
  onValue,
}: {
  valuation: ValuationOverview | null;
  onValue: () => void;
}) {
  const { t } = useTranslation();
  const action = t(valuation ? "transactions.updateValue" : "transactions.typeValue");
  return (
    <div className="flex items-center justify-between gap-3 px-4 pt-3">
      <p id="transactions-investment-text" className="text-muted">
        {valuation ? (
          <Trans
            i18nKey="transactions.difference"
            components={{ difference: <Amount amount={valuation.difference} kind="flow" /> }}
          />
        ) : (
          t("transactions.noValue")
        )}
      </p>
      <KeyTip label={action} keys={[t("common.keyCtrl"), "U"]} className="shrink-0">
        <Button
          id="transactions-value"
          variant={valuation ? "secondary" : "primary"}
          onClick={onValue}
        >
          {action}
        </Button>
      </KeyTip>
    </div>
  );
}
