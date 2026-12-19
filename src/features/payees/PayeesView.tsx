import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Band } from "../../ui/Band";
import { Button } from "../../ui/Button";
import { PayeesList } from "./PayeesList";
import { usePayees } from "./usePayees";

/** The view `payees` (PYV): its states, from loading to the list. */
export function PayeesView() {
  const { t } = useTranslation();
  const { state, reload } = usePayees();
  const [retrying, setRetrying] = useState(false);
  const retry = async () => {
    setRetrying(true);
    await reload();
    setRetrying(false);
  };

  if (state.status === "ready") {
    return <PayeesList payees={state.payees} nodes={state.nodes} />;
  }
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <Band title={t("payees.title")} />
      <div className="grid flex-1 place-items-center text-center">
        {state.status === "failed" && !retrying ? (
          <div>
            <p className="mb-3 font-semibold">{t("common.loadFailed")}</p>
            <Button id="payees-retry" variant="primary" onClick={() => void retry()}>
              {t("common.tryAgain")}
            </Button>
          </div>
        ) : (
          <p className="text-muted">{t("common.loading")}</p>
        )}
      </div>
    </section>
  );
}
