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
      { keys: [t("conventions.keyEnter")], label: t("accounts.close") },
      { keys: [t("conventions.keyEscape")], label: t("conventions.cancel") },
    ],
    shared: [
      { keys: [t("conventions.keyTab")], label: t("conventions.shortcutNextField") },
      {
        keys: [t("conventions.keyShift"), t("conventions.keyTab")],
        label: t("conventions.shortcutPreviousField"),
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
          <KeyTip label={t("conventions.cancel")} keys={[t("conventions.keyEscape")]}>
            <Button id="accounts-close-cancel" onClick={onCancel}>
              {t("conventions.cancel")}
            </Button>
          </KeyTip>
          {/* UXC-010: a dialog with no field opens on its main action. */}
          <KeyTip label={t("accounts.close")} keys={[t("conventions.keyEnter")]}>
            <Button id="accounts-close-confirm" variant="danger" onClick={onClose} autoFocus>
              {t("accounts.close")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <p>{t("accounts.closeText")}</p>
      <p className="rounded-ui border border-line-strong bg-bg px-2.5 py-2">
        {t("accounts.closeBalance")} <Amount cents={account.real_balance} kind="balance" />
      </p>
    </Dialog>
  );
}
