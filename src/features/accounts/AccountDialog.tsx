import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview, AccountType } from "../../bindings";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { byName } from "../../ui/lists";
import { Select } from "../../ui/Select";
import { TextArea } from "../../ui/TextArea";
import { TextField } from "../../ui/TextField";
import { AccountDialogHolders } from "./AccountDialogHolders";
import { Choice } from "./Choice";
import { ACCOUNT_TYPES } from "./presenter";
import { useAccountDialogForm } from "./useAccountDialogForm";
import { useAccountDialogKeys } from "./useAccountDialogKeys";
import { ValueLostDialog } from "./ValueLostDialog";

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
    stopAsking,
  } = useAccountDialogForm({ account, lists, groupId, onDone });

  const { onKeyDown, title, confirm, confirmKeys } = useAccountDialogKeys({
    account,
    onCancel,
    submit,
  });
  const dialog = (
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
          <Select
            id="accounts-dialog-group"
            aria-invalid={errors.account_group_id ? true : undefined}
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
          </Select>
        </Choice>
        <Choice
          label={t("accounts.fieldType")}
          error={errors.account_type}
          htmlFor="accounts-dialog-type"
        >
          <Select
            id="accounts-dialog-type"
            aria-invalid={errors.account_type ? true : undefined}
            value={type}
            onChange={(e) => changeType(e.target.value as AccountType)}
          >
            {ACCOUNT_TYPES.map((each) => (
              <option key={each} value={each}>
                {t(`accounts.types.${each}`)}
              </option>
            ))}
          </Select>
        </Choice>
        {investment && (
          <p className="col-span-2 rounded-ui bg-surface-2 px-3 py-2 text-muted">
            {t("accounts.investmentHint")}
          </p>
        )}
        <Choice
          label={t("accounts.fieldBank")}
          error={errors.bank_id}
          htmlFor="accounts-dialog-bank"
        >
          <Select
            id="accounts-dialog-bank"
            aria-invalid={errors.bank_id ? true : undefined}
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
          </Select>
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
          // ACV-660: what an investment opens with is what was already paid in.
          label={t(investment ? "accounts.fieldAlreadyPaidIn" : "accounts.fieldOpeningBalance")}
          value={openingBalance}
          onChange={(e) => {
            setOpeningBalance(e.target.value);
            touch("opening_balance");
          }}
          error={errors.opening_balance}
          inputMode="decimal"
        />
        {!investment && (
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
        )}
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
          <TextArea
            id="accounts-dialog-note"
            aria-invalid={errors.note ? true : undefined}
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
  return (
    <>
      {dialog}
      {asking && account?.valuation && (
        <ValueLostDialog
          name={account.name}
          valuation={account.valuation}
          onCancel={stopAsking}
          onConfirm={() => void submit(true)}
        />
      )}
    </>
  );
}
