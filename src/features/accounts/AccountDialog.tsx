import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview, AccountType } from "../../bindings";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { byName } from "../../ui/lists";
import { TextField } from "../../ui/TextField";
import { AccountDialogHolders } from "./AccountDialogHolders";
import { Choice } from "./Choice";
import { ACCOUNT_TYPES } from "./presenter";
import { useAccountDialogForm } from "./useAccountDialogForm";
import { useAccountDialogKeys } from "./useAccountDialogKeys";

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
  const { t } = useTranslation();
  const {
    language,
    name,
    setName,
    group,
    setGroup,
    type,
    setType,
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
  } = useAccountDialogForm({ account, lists, groupId, onDone });

  const { onKeyDown, title, confirm, confirmKeys } = useAccountDialogKeys({
    account,
    onCancel,
    submit,
  });
  return (
    <Dialog
      id="accounts-dialog"
      title={title}
      size="large"
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="accounts-dialog-cancel" onClick={onCancel}>
              {t("common.cancel")}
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
        <AccountDialogHolders
          lists={lists}
          holders={holders}
          changeHolders={changeHolders}
          errors={errors}
        />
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
          {t("common.changeFailed")}
        </p>
      )}
    </Dialog>
  );
}
