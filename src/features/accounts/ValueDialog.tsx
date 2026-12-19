import type { KeyboardEvent } from "react";
import { Trans, useTranslation } from "react-i18next";
import type { AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { useValueDialogForm } from "./useValueDialogForm";

/**
 * The value of an investment account and its date (the state `value`, ACV-580 to ACV-630). The
 * view `transactions` opens it too (TRV-330): the router mounts it there.
 */
export function ValueDialog({
  account,
  onClose,
}: {
  account: AccountOverview;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const { value, changeValue, date, changeDate, errors, failed, saving, form, submit } =
    useValueDialogForm(account, onClose);
  const title = t("accounts.valueTitle", { name: account.name });
  const confirmKeys = [t("common.keyCtrl"), t("common.keyEnter")];

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const target = event.target as HTMLElement;
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "Enter" && (event.ctrlKey || target.tagName === "INPUT")) {
      event.preventDefault();
      void submit();
    }
  }
  // KSV-030: the keys of the dialog.
  useShortcuts({
    title,
    keys: [
      { keys: confirmKeys, label: t("accounts.save") },
      { keys: [t("common.keyEscape")], label: t("common.cancel") },
    ],
    shared: [
      { keys: [t("common.keyTab")], label: t("common.shortcutNextField") },
      {
        keys: [t("common.keyShift"), t("common.keyTab")],
        label: t("common.shortcutPreviousField"),
      },
      { keys: [t("common.keyEnter")], label: t("common.shortcutEnterConfirms") },
    ],
  });
  return (
    <Dialog
      id="accounts-value"
      title={title}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="accounts-value-cancel" onClick={onClose}>
              {t("common.cancel")}
            </Button>
          </KeyTip>
          <KeyTip label={t("accounts.save")} keys={confirmKeys}>
            <Button
              id="accounts-value-submit"
              variant="primary"
              disabled={saving}
              onClick={() => void submit()}
            >
              {t("accounts.save")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <div ref={form} className="grid grid-cols-2 gap-x-3.5 gap-y-3">
        <TextField
          id="accounts-value-amount"
          label={t("accounts.fieldValue")}
          value={value}
          onChange={(e) => changeValue(e.target.value)}
          error={errors.value}
          inputMode="decimal"
          // UXC-010: the dialog opens with the focus on its first field.
          autoFocus
        />
        <TextField
          id="accounts-value-date"
          type="date"
          label={t("accounts.fieldValueDate")}
          value={date}
          onChange={(e) => changeDate(e.target.value)}
          error={errors.date}
        />
      </div>
      <p className="text-muted">
        <Trans
          i18nKey="accounts.valueText"
          components={{ paidIn: <Amount amount={account.bank_balance} kind="balance" /> }}
        />
      </p>
      {failed && (
        <p role="alert" className="text-small text-negative">
          {t("common.changeFailed")}
        </p>
      )}
    </Dialog>
  );
}
