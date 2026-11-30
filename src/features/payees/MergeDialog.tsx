import { type KeyboardEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import type { PayeeSummary } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { byName } from "../shared/lists";
import { ChoiceField } from "./ChoiceField";
import { usePayeeWrites } from "./usePayees";

/**
 * The dialog `merge` (PYV-060 to PYV-080): it chooses the payee `payee` is merged into, among
 * every other payee (PYV-240), none at first (PYV-170).
 */
export function MergeDialog({
  payee,
  payees,
  onCancel,
  onMerged,
}: {
  payee: PayeeSummary;
  payees: PayeeSummary[];
  onCancel: () => void;
  /** The payee kept, once the merge is made. */
  onMerged: (kept: PayeeSummary) => void;
}) {
  const { t, i18n } = useTranslation();
  const writes = usePayeeWrites();
  const others = byName(
    payees.filter((p) => p.payee_id !== payee.payee_id),
    i18n.language,
  );
  const [kept, setKept] = useState<string | null>(null);
  const [missing, setMissing] = useState(false);
  const [failed, setFailed] = useState(false);
  const [merging, setMerging] = useState(false);
  const keptPayee = others.find((p) => p.payee_id === kept) ?? null;

  async function submit() {
    if (merging) return;
    // PYV-220: no payee chosen, nothing is merged.
    if (!keptPayee) {
      setMissing(true);
      return;
    }
    setMerging(true);
    try {
      const failure = await writes.merge(payee.payee_id, keptPayee.payee_id);
      if (failure) setFailed(true);
      else onMerged(keptPayee);
    } finally {
      setMerging(false);
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const target = event.target as HTMLElement;
    if (event.key === "Escape") {
      // PYV-080, UXC-020.
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter" && (event.ctrlKey || target.tagName === "INPUT")) {
      // PYV-070, UXC-040, UXC-050.
      event.preventDefault();
      void submit();
    }
  }

  const title = t("payees.mergeTitle", { name: payee.name });
  const confirmKeys = [t("conventions.keyCtrl"), t("conventions.keyEnter")];
  // KSV-030: the keys of the dialog, then the conventions' that act in it.
  useShortcuts({
    title,
    keys: [
      { keys: confirmKeys, label: t("payees.merge") },
      { keys: [t("conventions.keyEscape")], label: t("conventions.cancel") },
    ],
    shared: [
      { keys: [t("conventions.keyTab")], label: t("conventions.shortcutNextField") },
      {
        keys: [t("conventions.keyShift"), t("conventions.keyTab")],
        label: t("conventions.shortcutPreviousField"),
      },
      { keys: [t("conventions.keyEnter")], label: t("conventions.shortcutEnterConfirms") },
      { keys: ["↑", "↓"], label: t("conventions.shortcutChoices") },
    ],
  });

  return (
    <Dialog
      id="payees-merge"
      title={title}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("conventions.cancel")} keys={[t("conventions.keyEscape")]}>
            <Button id="payees-merge-cancel" onClick={onCancel}>
              {t("conventions.cancel")}
            </Button>
          </KeyTip>
          <KeyTip label={t("payees.merge")} keys={confirmKeys}>
            <Button
              id="payees-merge-submit"
              variant="primary"
              disabled={merging}
              onClick={() => void submit()}
            >
              {t("payees.merge")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <ChoiceField
        id="payees-merge-kept"
        label={t("payees.mergeInto")}
        choices={others.map((p) => ({ id: p.payee_id, label: p.name }))}
        value={kept}
        onChange={(next) => {
          setKept(next);
          // UXC-240: a field's message goes when the field changes.
          setMissing(false);
          setFailed(false);
        }}
        error={missing ? t("payees.chooseKept") : undefined}
        autoFocus
      />
      <p className="text-xs text-muted">
        {keptPayee
          ? t("payees.mergeNote", { name: payee.name, kept: keptPayee.name })
          : t("payees.mergeNoteNone", { name: payee.name })}
      </p>
      {failed && (
        <p role="alert" className="text-small text-negative">
          {t("conventions.changeFailed")}
        </p>
      )}
    </Dialog>
  );
}
