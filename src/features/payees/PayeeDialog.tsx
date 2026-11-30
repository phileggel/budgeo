import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { PayeeId, PayeeSummary } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { type Choice, ChoiceField } from "./ChoiceField";
import type { PayeeField } from "./presenter";
import { usePayeeWrites } from "./usePayees";

type Errors = Partial<Record<PayeeField, string>>;

/**
 * The dialog `new`: it creates a payee (`payee` absent, PYV-020), or changes one, titled
 * "Change payee" and filled with its values (PYV-030). It shows each refusal at its field
 * (PYV-200, PYV-260, UXC-190).
 */
export function PayeeDialog({
  payee,
  categories,
  onCancel,
  onDone,
}: {
  payee?: PayeeSummary;
  /** Every category with its path, in the order of the tree (PYV-270). */
  categories: Choice[];
  onCancel: () => void;
  /** The payee saved: its identity and its name. */
  onDone: (id: PayeeId, name: string) => void;
}) {
  const { t } = useTranslation();
  const writes = usePayeeWrites();
  const [name, setName] = useState(payee?.name ?? "");
  // A default category no category has reads as none (the contract's get_payees).
  const [category, setCategory] = useState<string | null>(
    categories.some((c) => c.id === payee?.default_category_id)
      ? (payee?.default_category_id ?? null)
      : null,
  );
  const [note, setNote] = useState(payee?.note ?? "");
  const [errors, setErrors] = useState<Errors>({});
  const [failed, setFailed] = useState(false);
  const [saving, setSaving] = useState(false);
  const form = useRef<HTMLDivElement>(null);

  // UXC-190: the focus goes to the first refused field.
  useEffect(() => {
    if (Object.keys(errors).length === 0) return;
    form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [errors]);

  /** UXC-240: a field's message goes when the field changes. */
  function touch(field: PayeeField) {
    setFailed(false);
    setErrors((shown) => {
      if (!(field in shown)) return shown;
      const { [field]: _, ...rest } = shown;
      return rest;
    });
  }

  async function submit() {
    // One save at a time: a second Ctrl+Enter while saving does nothing.
    if (saving) return;
    setSaving(true);
    try {
      const values = {
        name,
        default_category_id: category,
        note: note.trim() === "" ? null : note,
      };
      const result = await writes.save(payee?.payee_id, values);
      if (result.saved) {
        onDone(result.id, name);
      } else if (result.refusals) {
        const next: Errors = {};
        for (const [field, key] of Object.entries(result.refusals))
          next[field as PayeeField] = t(key);
        setErrors(next);
      } else {
        setFailed(true);
      }
    } finally {
      setSaving(false);
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const target = event.target as HTMLElement;
    if (event.key === "Escape") {
      // PYV-050, UXC-020.
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter" && (event.ctrlKey || target.tagName === "INPUT")) {
      // PYV-040, UXC-040, UXC-050.
      event.preventDefault();
      void submit();
    }
  }

  const title = payee ? t("payees.changeTitle") : t("payees.newTitle");
  const confirm = payee ? t("payees.save") : t("payees.create");
  const confirmKeys = [t("conventions.keyCtrl"), t("conventions.keyEnter")];
  // KSV-030: the keys of the dialog, then the conventions' that act in it.
  useShortcuts({
    title,
    keys: [
      { keys: confirmKeys, label: confirm },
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
      id="payees-dialog"
      title={title}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("conventions.cancel")} keys={[t("conventions.keyEscape")]}>
            <Button id="payees-dialog-cancel" onClick={onCancel}>
              {t("conventions.cancel")}
            </Button>
          </KeyTip>
          <KeyTip label={confirm} keys={confirmKeys}>
            <Button
              id="payees-dialog-submit"
              variant="primary"
              disabled={saving}
              onClick={() => void submit()}
            >
              {confirm}
            </Button>
          </KeyTip>
        </>
      }
    >
      <div ref={form} className="flex flex-col gap-3">
        <TextField
          id="payees-dialog-name"
          label={t("payees.fieldName")}
          value={name}
          onChange={(e) => {
            setName(e.target.value);
            touch("name");
          }}
          error={errors.name}
          // UXC-010: the dialog opens with the focus on its first field.
          autoFocus
        />
        <ChoiceField
          id="payees-dialog-category"
          label={t("payees.fieldCategory")}
          choices={categories}
          none={t("payees.none")}
          value={category}
          onChange={(next) => {
            setCategory(next);
            touch("default_category_id");
          }}
          error={errors.default_category_id}
        />
        <TextField
          id="payees-dialog-note"
          label={t("payees.fieldNote")}
          value={note}
          onChange={(e) => {
            setNote(e.target.value);
            touch("note");
          }}
          error={errors.note}
        />
      </div>
      {failed && (
        <p role="alert" className="text-small text-negative">
          {t("conventions.changeFailed")}
        </p>
      )}
    </Dialog>
  );
}
