import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview, AccountType, AccountValues } from "../../bindings";
import { readAmount } from "../../ui/text";
import { type AccountField, amountForInput, today } from "./presenter";
import { useAccountCheck, useAccountSave } from "./useAccounts";

export type Errors = Partial<Record<AccountField, string>>;

/**
 * The account dialog's values and their refusals, and its save (ACV-030 to ACV-080,
 * UXC-190).
 */
export function useAccountDialogForm({
  account,
  lists,
  groupId,
  onDone,
}: {
  account?: AccountOverview;
  lists: AccountLists;
  groupId: string;
  onDone: (created?: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const saveAccount = useAccountSave();
  const checkAccount = useAccountCheck();
  const language = i18n.language;
  const onlyHolder = lists.holders.length === 1 ? [lists.holders[0].holder_id] : [];
  const [name, setName] = useState(account?.name ?? "");
  const [group, setGroup] = useState(account?.account_group_id ?? groupId);
  const [type, setType] = useState<AccountType>(account?.account_type ?? "current");
  const [bank, setBank] = useState(account?.bank_id ?? "");
  const [holders, setHolders] = useState<string[]>(account?.holder_ids ?? onlyHolder);
  const [number, setNumber] = useState(account?.account_number ?? "");
  const [openingDate, setOpeningDate] = useState(account?.opening_date ?? today());
  const [openingBalance, setOpeningBalance] = useState(
    amountForInput(account?.opening_balance ?? 0, language),
  );
  const [overdraft, setOverdraft] = useState(
    account?.overdraft_limit == null ? "" : amountForInput(account.overdraft_limit, language),
  );
  const [leftOut, setLeftOut] = useState(account?.left_out_of_totals ?? false);
  const [note, setNote] = useState(account?.note ?? "");
  const [errors, setErrors] = useState<Errors>({});
  const [failed, setFailed] = useState(false);
  const [saving, setSaving] = useState(false);
  // ACV-700: whether the owner is asked before the value is erased.
  const [asking, setAsking] = useState(false);
  const investment = type === "investment";
  const form = useRef<HTMLDivElement>(null);
  // UXC-190: the focus goes to the first refused field.
  useEffect(() => {
    if (Object.keys(errors).length === 0) return;
    form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [errors]);

  /** UXC-240: a field's message goes when the field changes. */
  function touch(field: AccountField) {
    setFailed(false);
    setErrors((shown) => {
      if (!(field in shown)) return shown;
      const { [field]: _, ...rest } = shown;
      return rest;
    });
  }

  function changeHolders(next: string[]) {
    setHolders(next);
    touch("holder_ids");
  }

  /** ACV-610, ACV-680: the fields change with the type; what was typed in each stays. */
  function changeType(next: AccountType) {
    setType(next);
    touch("account_type");
    touch("overdraft_limit");
  }

  /** `erasing`: the owner agreed to lose the value (ACV-710). */
  async function submit(erasing = false) {
    // One save at a time: a second Ctrl+Enter while saving does nothing.
    if (saving) return;
    setAsking(false);
    setSaving(true);
    try {
      await save(erasing);
    } finally {
      setSaving(false);
    }
  }

  async function save(erasing: boolean) {
    const found: Errors = {};
    const balance = readAmount(openingBalance);
    if ("problem" in balance) {
      found.opening_balance = t(
        balance.problem === "fraction" ? "common.amountFraction" : "common.amountUnreadable",
      );
    }
    // ACV-660: an investment's dialog offers no overdraft limit.
    const limit = investment || overdraft.trim() === "" ? null : readAmount(overdraft);
    if (limit && "problem" in limit) {
      found.overdraft_limit = t(
        limit.problem === "fraction" ? "common.amountFraction" : "common.amountUnreadable",
      );
    }
    const dateRead = /^\d{4}-\d{2}-\d{2}$/.test(openingDate);
    if (!dateRead) {
      found.opening_date = t("common.dateUnreadable");
    }
    // UXC-190: an unreadable value is sent as any value the core does not check (ACC-240,
    // ACC-250) or as none (ACC-190), so the core's refusals show beside it.
    const values: AccountValues = {
      name,
      account_group_id: group,
      account_type: type,
      bank_id: bank === "" ? null : bank,
      holder_ids: holders,
      account_number: number.trim() === "" ? null : number,
      note: note.trim() === "" ? null : note,
      opening_date: dateRead ? openingDate : (account?.opening_date ?? today()),
      opening_balance: "amount" in balance ? balance.amount : 0,
      overdraft_limit: limit && "amount" in limit ? limit.amount : null,
      left_out_of_totals: leftOut,
    };
    if (Object.keys(found).length > 0) {
      return showRefusals(await checkAccount(account?.account_id, values), found);
    }
    // ACV-700: asked once nothing is refused, so that the answer is what is saved.
    if (account?.valuation && !investment && !erasing) {
      const refused = await checkAccount(account.account_id, values);
      if (Object.keys(refused).length === 0) return setAsking(true);
      return showRefusals(refused);
    }
    const result = await saveAccount(account?.account_id, values);
    if (result.saved) {
      onDone(result.created);
    } else if (result.refusals) {
      showRefusals(result.refusals);
    } else {
      setFailed(true);
    }
  }

  /** The core's refusals, under the messages `found` here (UXC-190). */
  function showRefusals(refused: Errors, found: Errors = {}) {
    const next: Errors = {};
    for (const [field, key] of Object.entries(refused)) next[field as AccountField] = t(key);
    setErrors({ ...next, ...found });
    setFailed(false);
  }

  return {
    language,
    name,
    setName,
    group,
    setGroup,
    type,
    changeType,
    investment,
    bank,
    setBank,
    holders,
    number,
    setNumber,
    openingDate,
    setOpeningDate,
    openingBalance,
    setOpeningBalance,
    overdraft,
    setOverdraft,
    leftOut,
    setLeftOut,
    note,
    setNote,
    errors,
    failed,
    saving,
    form,
    touch,
    changeHolders,
    submit,
    asking,
    stopAsking: () => setAsking(false),
  };
}
