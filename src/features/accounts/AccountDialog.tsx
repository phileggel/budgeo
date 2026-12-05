import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview, AccountType, AccountValues } from "../../bindings";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { byName } from "../shared/lists";
import { readAmount } from "../shared/text";
import { Choice } from "./Choice";
import { ACCOUNT_TYPES, type AccountField, amountForInput, today } from "./presenter";
import { useAccountCheck, useAccountSave } from "./useAccounts";

type Errors = Partial<Record<AccountField, string>>;

const fieldClass =
  "h-row w-full rounded-ui border border-line-strong bg-surface px-2 text-text outline-none focus:border-accent";

/**
 * The account dialog, to create an account (`account` absent) or change one (ACV-030 to
 * ACV-080). It starts with the values of ACV-220 to ACV-230 and shows each refusal at its
 * field (UXC-190).
 */
export function AccountDialog({
  account,
  lists,
  groupId,
  onCancel,
  onDone,
}: {
  account?: AccountOverview;
  lists: AccountLists;
  groupId: string;
  onCancel: () => void;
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
  const form = useRef<HTMLDivElement>(null);
  // UXC-190: the focus goes to the first refused field.
  useEffect(() => {
    if (Object.keys(errors).length === 0) return;
    form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [errors]);

  const [holderQuery, setHolderQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const holderName = (id: string) => lists.holders.find((h) => h.holder_id === id)?.name ?? id;
  const others = byName(
    lists.holders.filter((holder) => !holders.includes(holder.holder_id)),
    language,
  );
  const matching = others.filter((holder) =>
    holder.name.toLocaleLowerCase(language).includes(holderQuery.toLocaleLowerCase(language)),
  );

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
    const found: Errors = {};
    const balance = readAmount(openingBalance);
    if ("problem" in balance) {
      found.opening_balance = t(
        balance.problem === "fraction"
          ? "conventions.amountFraction"
          : "conventions.amountUnreadable",
      );
    }
    const limit = overdraft.trim() === "" ? null : readAmount(overdraft);
    if (limit && "problem" in limit) {
      found.overdraft_limit = t(
        limit.problem === "fraction"
          ? "conventions.amountFraction"
          : "conventions.amountUnreadable",
      );
    }
    const dateRead = /^\d{4}-\d{2}-\d{2}$/.test(openingDate);
    if (!dateRead) {
      found.opening_date = t("conventions.dateUnreadable");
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
      opening_balance: "cents" in balance ? balance.cents : 0,
      overdraft_limit: limit && "cents" in limit ? limit.cents : null,
      left_out_of_totals: leftOut,
    };
    if (Object.keys(found).length > 0) {
      const refused = await checkAccount(account?.account_id, values);
      const next: Errors = {};
      for (const [field, key] of Object.entries(refused)) next[field as AccountField] = t(key);
      setErrors({ ...next, ...found });
      setFailed(false);
      return;
    }
    const result = await saveAccount(account?.account_id, values);
    if (result.saved) {
      onDone(result.created);
    } else if (result.refusals) {
      const next: Errors = {};
      for (const [field, key] of Object.entries(result.refusals))
        next[field as AccountField] = t(key);
      setErrors(next);
      setFailed(false);
    } else {
      setFailed(true);
    }
  }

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
  const confirmKeys = [t("conventions.keyCtrl"), t("conventions.keyEnter")];
  // KSV-030: the keys of the dialog.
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
      { keys: [t("conventions.keySpace")], label: t("conventions.shortcutYesNo") },
      { keys: ["↑", "↓"], label: t("conventions.shortcutChoices") },
      { keys: [t("conventions.keyBackspace")], label: t("conventions.shortcutRemoveChoice") },
    ],
  });
  return (
    <Dialog
      id="accounts-dialog"
      title={title}
      size="large"
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("conventions.cancel")} keys={[t("conventions.keyEscape")]}>
            <Button id="accounts-dialog-cancel" onClick={onCancel}>
              {t("conventions.cancel")}
            </Button>
          </KeyTip>
          <KeyTip label={confirm} keys={confirmKeys}>
            <Button
              id="accounts-dialog-submit"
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
      <div ref={form} className="grid grid-cols-2 gap-x-3.5 gap-y-3">
        <TextField
          className="col-span-2"
          id="accounts-dialog-name"
          label={t("accounts.fieldName")}
          value={name}
          onChange={(e) => {
            setName(e.target.value);
            touch("name");
          }}
          error={errors.name}
          // UXC-010: the dialog opens with the focus on its first field.
          autoFocus
        />
        <Choice
          label={t("accounts.fieldGroup")}
          error={errors.account_group_id}
          htmlFor="accounts-dialog-group"
        >
          <select
            id="accounts-dialog-group"
            aria-invalid={errors.account_group_id ? true : undefined}
            className={fieldClass}
            value={group}
            onChange={(e) => {
              setGroup(e.target.value);
              touch("account_group_id");
            }}
          >
            {lists.account_groups.map((g) => (
              <option key={g.account_group_id} value={g.account_group_id}>
                {g.name}
              </option>
            ))}
          </select>
        </Choice>
        <Choice label={t("accounts.fieldType")} htmlFor="accounts-dialog-type">
          <select
            id="accounts-dialog-type"
            className={fieldClass}
            value={type}
            onChange={(e) => setType(e.target.value as AccountType)}
          >
            {ACCOUNT_TYPES.map((each) => (
              <option key={each} value={each}>
                {t(`accounts.types.${each}`)}
              </option>
            ))}
          </select>
        </Choice>
        <Choice
          label={t("accounts.fieldBank")}
          error={errors.bank_id}
          htmlFor="accounts-dialog-bank"
        >
          <select
            id="accounts-dialog-bank"
            aria-invalid={errors.bank_id ? true : undefined}
            className={fieldClass}
            value={bank}
            onChange={(e) => {
              setBank(e.target.value);
              touch("bank_id");
            }}
          >
            <option value="">{t("accounts.noBank")}</option>
            {byName(lists.banks, language).map((b) => (
              <option key={b.bank_id} value={b.bank_id}>
                {b.name}
              </option>
            ))}
          </select>
        </Choice>
        <Choice
          label={t("accounts.fieldHolders")}
          error={errors.holder_ids}
          htmlFor="accounts-dialog-add-holder"
        >
          <div className="relative flex min-h-row flex-wrap items-center gap-1.5 rounded-ui border border-line-strong px-1.5">
            {byName(
              holders.map((id) => ({ id, name: holderName(id) })),
              language,
            ).map(({ id, name: holder }) => (
              <span key={id} className="rounded-ui bg-surface-2 px-1.5 text-xs">
                {holder}{" "}
                <button
                  id={`accounts-dialog-remove-holder-${id}`}
                  type="button"
                  aria-label={t("accounts.removeHolder", { name: holder })}
                  onClick={() => changeHolders(holders.filter((h) => h !== id))}
                >
                  ×
                </button>
              </span>
            ))}
            <input
              id="accounts-dialog-add-holder"
              role="combobox"
              aria-expanded={holderQuery !== "" && matching.length > 0}
              aria-controls="accounts-dialog-holder-choices"
              aria-activedescendant={
                matching[highlight]
                  ? `accounts-dialog-holder-${matching[highlight].holder_id}`
                  : undefined
              }
              aria-label={t("accounts.addHolder")}
              aria-invalid={errors.holder_ids ? true : undefined}
              className="h-6 min-w-16 flex-1 bg-transparent outline-hidden"
              placeholder={others.length > 0 ? t("accounts.addHolderHint") : ""}
              value={holderQuery}
              onChange={(e) => {
                setHolderQuery(e.target.value);
                setHighlight(0);
              }}
              onKeyDown={(e) => {
                // UXC-210: typing narrows the choices, Enter adds the one highlighted.
                if (e.key === "Enter" && !e.ctrlKey) {
                  e.preventDefault();
                  e.stopPropagation();
                  const chosen = matching[highlight];
                  if (chosen) {
                    changeHolders([...holders, chosen.holder_id]);
                    setHolderQuery("");
                    setHighlight(0);
                  }
                } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                  e.preventDefault();
                  const step = e.key === "ArrowDown" ? 1 : -1;
                  setHighlight((at) => Math.max(0, Math.min(matching.length - 1, at + step)));
                } else if (e.key === "Backspace" && holderQuery === "" && holders.length > 0) {
                  // UXC-220: Backspace in the empty field removes the last holder added.
                  changeHolders(holders.slice(0, -1));
                }
              }}
            />
            {holderQuery !== "" && matching.length > 0 && (
              <div
                id="accounts-dialog-holder-choices"
                role="listbox"
                className="absolute top-full left-0 z-20 mt-1 w-full rounded-ui border border-line-strong bg-surface py-1 shadow"
              >
                {matching.map((holder, index) => (
                  // UXC-490: a click on a choice adds it, as Enter does.
                  <div
                    key={holder.holder_id}
                    id={`accounts-dialog-holder-${holder.holder_id}`}
                    role="option"
                    aria-selected={index === highlight}
                    tabIndex={-1}
                    onMouseDown={(e) => e.preventDefault()}
                    onMouseEnter={() => setHighlight(index)}
                    onClick={() => {
                      changeHolders([...holders, holder.holder_id]);
                      setHolderQuery("");
                      setHighlight(0);
                    }}
                    onKeyDown={() => {}}
                    className={`cursor-default px-2 py-1 ${index === highlight ? "bg-accent-soft" : ""}`}
                  >
                    {holder.name}
                  </div>
                ))}
              </div>
            )}
          </div>
        </Choice>
        <TextField
          className="col-span-2"
          id="accounts-dialog-number"
          label={t("accounts.fieldAccountNumber")}
          value={number}
          onChange={(e) => {
            setNumber(e.target.value);
            touch("account_number");
          }}
          error={errors.account_number}
        />
        <TextField
          id="accounts-dialog-opening-date"
          type="date"
          label={t("accounts.fieldOpeningDate")}
          value={openingDate}
          onChange={(e) => {
            setOpeningDate(e.target.value);
            touch("opening_date");
          }}
          error={errors.opening_date}
        />
        <TextField
          id="accounts-dialog-opening-balance"
          label={t("accounts.fieldOpeningBalance")}
          value={openingBalance}
          onChange={(e) => {
            setOpeningBalance(e.target.value);
            touch("opening_balance");
          }}
          error={errors.opening_balance}
          inputMode="decimal"
        />
        <div>
          <TextField
            id="accounts-dialog-overdraft"
            label={t("accounts.fieldOverdraftLimit")}
            value={overdraft}
            onChange={(e) => {
              setOverdraft(e.target.value);
              touch("overdraft_limit");
            }}
            error={errors.overdraft_limit}
            inputMode="decimal"
            placeholder={t("accounts.notGiven")}
          />
          {!errors.overdraft_limit && (
            <p className="mt-1 text-small text-muted">{t("accounts.overdraftHint")}</p>
          )}
        </div>
        <Choice label={t("accounts.fieldTotals")}>
          <Checkbox
            id="accounts-dialog-left-out"
            className="h-row"
            label={t("accounts.leftOutOfTotals")}
            checked={leftOut}
            onChange={(e) => setLeftOut(e.target.checked)}
          />
        </Choice>
        <Choice
          label={t("accounts.fieldNote")}
          error={errors.note}
          wide
          htmlFor="accounts-dialog-note"
        >
          <textarea
            id="accounts-dialog-note"
            aria-invalid={errors.note ? true : undefined}
            className="h-14 w-full rounded-ui border border-line-strong bg-surface px-2 py-1.5 text-text outline-none focus:border-accent"
            value={note}
            onChange={(e) => {
              setNote(e.target.value);
              touch("note");
            }}
          />
        </Choice>
      </div>
      {failed && (
        <p role="alert" className="text-small text-negative">
          {t("conventions.changeFailed")}
        </p>
      )}
    </Dialog>
  );
}
