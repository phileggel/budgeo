import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId } from "../../bindings";
import { Button } from "../../ui/Button";
import { AccountsList } from "./AccountsList";
import { Centered } from "./Centered";
import { useAccounts } from "./useAccounts";

/**
 * The view `accounts` (ACV): its states, its keys and its dialogs. `onOpen` opens an account's
 * transactions (ACV-500); `cameFrom` is the account whose transactions the owner comes back
 * from (ACV-510).
 */
export function AccountsView({
  onOpen,
  cameFrom,
}: {
  onOpen: (accountId: AccountId) => void;
  cameFrom?: AccountId;
}) {
  const { t } = useTranslation();
  const { state, reload } = useAccounts();
  const [retrying, setRetrying] = useState(false);
  const retry = async () => {
    setRetrying(true);
    await reload();
    setRetrying(false);
  };

  if (state.status === "loading" || retrying) {
    return (
      <Centered>
        <p className="text-muted">{t("common.loading")}</p>
      </Centered>
    );
  }
  if (state.status === "failed") {
    return (
      <Centered>
        <p className="mb-3 font-semibold">{t("common.loadFailed")}</p>
        <Button id="accounts-retry" variant="primary" onClick={() => void retry()}>
          {t("common.tryAgain")}
        </Button>
      </Centered>
    );
  }
  return (
    <>
      {state.stale && (
        <p
          role="alert"
          className="mb-2 flex items-center gap-3 rounded-ui bg-negative/10 px-4 py-2 text-negative"
        >
          {t("common.loadFailed")}
          <Button id="accounts-retry-stale" onClick={() => void reload()}>
            {t("common.tryAgain")}
          </Button>
        </p>
      )}
      <AccountsList
        overview={state.overview}
        lists={state.lists}
        onOpen={onOpen}
        cameFrom={cameFrom}
      />
    </>
  );
}
