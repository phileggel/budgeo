import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import type { AccountOverview } from "../../bindings";
import { useShortcuts } from "../../ui/shortcuts";

/** The account dialog's title, its confirm button and its keys (KSV-030). */
export function useAccountDialogKeys({
  account,
  onCancel,
  submit,
}: {
  account?: AccountOverview;
  onCancel: () => void;
  submit: () => Promise<void>;
}) {
  const { t } = useTranslation();
  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const target = event.target as HTMLElement;
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter" && (event.ctrlKey || target.tagName === "INPUT")) {
      event.preventDefault();
      void submit();
    }
  }

  const title = account ? t("accounts.editTitle", { name: account.name }) : t("accounts.newTitle");
  const confirm = account ? t("accounts.save") : t("accounts.create");
  const confirmKeys = [t("common.keyCtrl"), t("common.keyEnter")];
  // KSV-030: the keys of the dialog.
  useShortcuts({
    title,
    keys: [
      { keys: confirmKeys, label: confirm },
      { keys: [t("common.keyEscape")], label: t("common.cancel") },
    ],
    shared: [
      { keys: [t("common.keyTab")], label: t("common.shortcutNextField") },
      {
        keys: [t("common.keyShift"), t("common.keyTab")],
        label: t("common.shortcutPreviousField"),
      },
      { keys: [t("common.keyEnter")], label: t("common.shortcutEnterConfirms") },
      { keys: [t("common.keySpace")], label: t("common.shortcutYesNo") },
      { keys: ["↑", "↓"], label: t("common.shortcutChoices") },
      { keys: [t("common.keyBackspace")], label: t("common.shortcutRemoveChoice") },
    ],
  });
  return { onKeyDown, title, confirm, confirmKeys };
}
