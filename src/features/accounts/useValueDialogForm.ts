import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountOverview } from "../../bindings";
import { readAmount } from "../../ui/text";
import { amountForInput, today } from "./presenter";
import { useValueWrites } from "./useAccounts";

/** The value dialog's two fields, their refusals and its save (ACV-590 to ACV-630, UXC-190). */
export function useValueDialogForm(account: AccountOverview, onDone: () => void) {
  const { t, i18n } = useTranslation();
  const writes = useValueWrites();
  const held = account.valuation;
  const [value, setValue] = useState(held ? amountForInput(held.amount, i18n.language) : "");
  const [valueChanged, setValueChanged] = useState(false);
  const [typedDate, setTypedDate] = useState<string | null>(null);
  const [errors, setErrors] = useState<{ value?: string; date?: string }>({});
  const [failed, setFailed] = useState(false);
  const [saving, setSaving] = useState(false);
  const form = useRef<HTMLDivElement>(null);
  // ACV-630: a value changed is today's, unless the owner types its date.
  const date = typedDate ?? (valueChanged || !held ? today() : held.valuation_date);

  // UXC-190: the focus goes to the first refused field.
  useEffect(() => {
    if (!errors.value && !errors.date) return;
    form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [errors]);

  /** UXC-240: a field's message goes when the field changes. */
  function changeValue(text: string) {
    setValue(text);
    setValueChanged(true);
    setFailed(false);
    setErrors(({ date }) => ({ date }));
  }

  function changeDate(text: string) {
    setTypedDate(text);
    setFailed(false);
    setErrors(({ value }) => ({ value }));
  }

  async function submit() {
    // One save at a time: a second Ctrl+Enter while saving does nothing.
    if (saving) return;
    setSaving(true);
    try {
      await save();
    } finally {
      setSaving(false);
    }
  }

  async function save() {
    // ACV-590: an empty value is removed, whatever the date.
    if (value.trim() === "") return ended(await writes.remove(account.account_id));
    const read = readAmount(value);
    const dateError = /^\d{4}-\d{2}-\d{2}$/.test(date) ? undefined : t("common.dateUnreadable");
    if ("problem" in read) {
      const key = read.problem === "fraction" ? "common.amountFraction" : "common.amountUnreadable";
      return setErrors({ value: t(key), date: dateError });
    }
    if (dateError) {
      const refusal = await writes.check(account.account_id, read.amount);
      return setErrors({ value: refusal ? t(refusal) : undefined, date: dateError });
    }
    ended(await writes.save(account.account_id, read.amount, date));
  }

  function ended(result: Awaited<ReturnType<typeof writes.save>>) {
    if (result.saved) onDone();
    else if (result.refusal) setErrors({ value: t(result.refusal) });
    else setFailed(true);
  }

  return { value, changeValue, date, changeDate, errors, failed, saving, form, submit };
}
