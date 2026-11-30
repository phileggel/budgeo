import { useState } from "react";
import { useTranslation } from "react-i18next";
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
      <header className="border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("payees.title")}</h1>
      </header>
      <div className="grid flex-1 place-items-center text-center">
        {state.status === "failed" && !retrying ? (
          <div>
            <p className="mb-3 font-semibold">{t("conventions.loadFailed")}</p>
            <Button id="payees-retry" variant="primary" onClick={() => void retry()}>
              {t("conventions.tryAgain")}
            </Button>
          </div>
        ) : (
          <p className="text-muted">{t("conventions.loading")}</p>
        )}
      </div>
    </section>
  );
}
