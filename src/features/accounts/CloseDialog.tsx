import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import type { AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";

/** The question before an account is closed (ACV-090, ACV-100, ACV-270; UXC-070). */
export function CloseDialog({
  account,
  onCancel,
  onClose,
}: {
  account: AccountOverview;
  onCancel: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter") {
      // Enter answers with the focused button: no on "Cancel", yes anywhere else.
      event.preventDefault();
      if ((event.target as HTMLElement).id === "accounts-close-cancel") onCancel();
      else onClose();
    }
  }
  // KSV-030: the keys of the dialog.
  useShortcuts({
    title: t("accounts.closeTitle", { name: account.name }),
    keys: [
      { keys: [t("common.keyEnter")], label: t("accounts.close") },
      { keys: [t("common.keyEscape")], label: t("common.cancel") },
    ],
    shared: [
      { keys: [t("common.keyTab")], label: t("common.shortcutNextField") },
      {
        keys: [t("common.keyShift"), t("common.keyTab")],
        label: t("common.shortcutPreviousField"),
      },
    ],
  });
  return (
    <Dialog
      id="accounts-close"
      title={t("accounts.closeTitle", { name: account.name })}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="accounts-close-cancel" onClick={onCancel}>
              {t("common.cancel")}
            </Button>
          </KeyTip>
          {/* UXC-010: a dialog with no field opens on its main action. */}
          <KeyTip label={t("accounts.close")} keys={[t("common.keyEnter")]}>
            <Button id="accounts-close-confirm" variant="danger" onClick={onClose} autoFocus>
              {t("accounts.close")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <p>{t("accounts.closeText")}</p>
      <p className="flex items-center justify-between rounded-ui bg-field px-3 py-2.5">
        <span>{t("accounts.closeBalance")}</span>{" "}
        <Amount amount={account.real_balance} kind="balance" />
      </p>
    </Dialog>
  );
}
