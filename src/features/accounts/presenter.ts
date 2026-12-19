import type {
  AccountGroupOverview,
  AccountOverview,
  AccountsError,
  AccountsOverview,
  AccountType,
  Refusal,
  TransactionRefusal,
  TransactionsError,
} from "../../bindings";
import { shownCents } from "../../ui/amounts";

/** The account types in the order of ACC-160 (ACV-390 departs from UXC-140). */
export const ACCOUNT_TYPES: AccountType[] = [
  "current",
  "savings",
  "deferred_debit_card",
  "loan",
  "investment",
  "cash",
];

/** The account groups with the accounts shown: closed ones only when asked (ACV-020). */
export function shownGroups(
  overview: AccountsOverview,
  showClosed: boolean,
): AccountGroupOverview[] {
  return overview.account_groups.map((group) => ({
    ...group,
    accounts: group.accounts.filter((account) => showClosed || account.account_state === "open"),
  }));
}

/** Whether the account is closed (ACV-520). */
export function isClosed(overview: AccountsOverview, accountId: string): boolean {
  return overview.account_groups.some((group) =>
    group.accounts.some(
      (account) => account.account_id === accountId && account.account_state === "closed",
    ),
  );
}

/** The accounts shown, in the order the list shows them. */
export function shownAccounts(groups: AccountGroupOverview[]): AccountOverview[] {
  return groups.flatMap((group) => group.accounts);
}

/** An amount as the owner edits it, in the interface's language, without the currency. */
export function amountForInput(amount: number, language: string): string {
  return new Intl.NumberFormat(language, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    useGrouping: false,
  }).format(shownCents(amount) / 100);
}

/** The field of the account dialog a refusal belongs to; none for a valuation's. */
export function refusalField(refusal: Refusal): AccountField | null {
  switch (refusal) {
    case "name_empty":
    case "name_too_long":
    case "name_taken":
      return "name";
    case "account_number_too_long":
    case "account_number_taken":
      return "account_number";
    case "note_too_long":
      return "note";
    case "negative_overdraft_limit":
      return "overdraft_limit";
    case "holder_repeated":
    case "holder_unknown":
      return "holder_ids";
    case "account_group_unknown":
      return "account_group_id";
    case "bank_unknown":
      return "bank_id";
    case "holds_plain_transactions":
      return "account_type";
    case "not_an_investment":
    case "negative_valuation":
      return null;
  }
}

export type AccountField =
  | "name"
  | "account_group_id"
  | "account_type"
  | "bank_id"
  | "holder_ids"
  | "account_number"
  | "note"
  | "opening_date"
  | "opening_balance"
  | "overdraft_limit";

export type ListKind = "account_groups" | "banks" | "holders" | "payment_methods";

/** The translation key of a refusal's message, for an account or an item of a list. */
export function refusalMessage(
  refusal: Refusal | TransactionRefusal,
  kind: "account" | ListKind,
): string {
  switch (refusal) {
    case "name_empty":
      return "common.nameEmpty";
    case "name_too_long":
      return "common.nameTooLong";
    case "name_taken":
      return {
        account: "accounts.nameTaken",
        account_groups: "accounts.accountGroupNameTaken",
        banks: "accounts.bankNameTaken",
        holders: "accounts.holderNameTaken",
        payment_methods: "accounts.paymentMethodNameTaken",
      }[kind];
    case "account_number_too_long":
      return "accounts.accountNumberTooLong";
    case "account_number_taken":
      return "accounts.accountNumberTaken";
    case "note_too_long":
      return "accounts.noteTooLong";
    case "negative_overdraft_limit":
      return "accounts.negativeOverdraftLimit";
    case "holds_plain_transactions":
      return "accounts.holdsPlainTransactions";
    case "negative_valuation":
      return "accounts.negativeValue";
    default:
      return "common.changeFailed";
  }
}

/** The owner's local date of the day, as `YYYY-MM-DD` (ACC-150). */
export function today(now: Date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** The message of a failed change of a list's item (ACV-370 to ACV-380, ACV-530, ACV-540; UXC-280). */
export function listFailure(
  error: AccountsError | TransactionsError,
  kind: ListKind,
  name: string,
): { key: string; values?: Record<string, string | number> } {
  if (error.code === "refused") return { key: refusalMessage(error.refusals[0], kind) };
  if (error.code === "in_use")
    return { key: "accounts.inUse", values: { name, count: error.account_count } };
  if (error.code === "has_transactions")
    return {
      key: "accounts.paymentMethodInUse",
      values: { name, count: error.transaction_count },
    };
  return { key: "common.changeFailed" };
}

/** The messages of a refused account, by field; none when the failure is not a refusal. */
export function accountRefusals(
  error: AccountsError,
): Partial<Record<AccountField, string>> | null {
  if (error.code !== "refused") return null;
  const messages: Partial<Record<AccountField, string>> = {};
  for (const refusal of error.refusals) {
    const field = refusalField(refusal);
    if (field) messages[field] ??= refusalMessage(refusal, "account");
  }
  return messages;
}

/** The message of a refused value (ACV-690); none when the failure is not the value's. */
export function valueRefusal(error: AccountsError): string | null {
  if (error.code !== "refused" || !error.refusals.includes("negative_valuation")) return null;
  return refusalMessage("negative_valuation", "account");
}

/** What an investment account's row says of its value (ACV-650). */
export function valueNote(
  account: AccountOverview,
  shownDate: (date: string) => string,
): { key: string; values: { date?: string } } {
  const { valuation } = account;
  if (!valuation) return { key: "accounts.valueNone", values: {} };
  return {
    key: valuation.has_later_transactions ? "accounts.valueOnThenTransfers" : "accounts.valueOn",
    values: { date: shownDate(valuation.valuation_date) },
  };
}
