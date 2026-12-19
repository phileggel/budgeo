import type { KeyboardEvent } from "react";
import { Trans, useTranslation } from "react-i18next";
import type { ValuationOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { dateFormatter } from "../../ui/dates";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";

/**
 * The question before an investment account that has a value becomes another type (the state
 * `value-lost`, ACV-700 to ACV-730; UXC-070).
 */
export function ValueLostDialog({
  name,
  valuation,
  onCancel,
  onConfirm,
}: {
  name: string;
  valuation: ValuationOverview;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const { t, i18n } = useTranslation();
  const title = t("accounts.valueLostTitle", { name });
  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter") {
      // Enter answers with the focused button: no on "Cancel", yes anywhere else.
      event.preventDefault();
      if ((event.target as HTMLElement).id === "accounts-value-lost-cancel") onCancel();
      else onConfirm();
    }
  }
  // KSV-030: the keys of the dialog.
  useShortcuts({
    title,
    keys: [
      { keys: [t("common.keyEnter")], label: t("accounts.changeType") },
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
      id="accounts-value-lost"
      title={title}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="accounts-value-lost-cancel" onClick={onCancel}>
              {t("common.cancel")}
            </Button>
          </KeyTip>
          {/* UXC-010: a dialog with no field opens on its main action. */}
          <KeyTip label={t("accounts.changeType")} keys={[t("common.keyEnter")]}>
            <Button
              id="accounts-value-lost-confirm"
              variant="primary"
              onClick={onConfirm}
              autoFocus
            >
              {t("accounts.changeType")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <p>
        <Trans
          i18nKey="accounts.valueLostText"
          values={{ date: dateFormatter(i18n.language)(valuation.valuation_date) }}
          components={{ amount: <Amount amount={valuation.amount} kind="balance" /> }}
        />
      </p>
    </Dialog>
  );
}
