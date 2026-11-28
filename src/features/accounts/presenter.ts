import type {
  AccountGroupOverview,
  AccountOverview,
  AccountsError,
  AccountsOverview,
  AccountType,
  Refusal,
} from "../../bindings";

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

/** The accounts shown, in the order the list shows them. */
export function shownAccounts(groups: AccountGroupOverview[]): AccountOverview[] {
  return groups.flatMap((group) => group.accounts);
}

/**
 * Who is selected once the list changes (UXC-090, UXC-100): the selected account if still
 * shown, else the one after it in the old list, else the one before, else the first shown.
 */
export function nextSelection(
  before: string[],
  after: string[],
  selected: string | null,
): string | null {
  if (after.length === 0) return null;
  if (selected !== null && after.includes(selected)) return selected;
  if (selected === null) return after[0];
  const index = before.indexOf(selected);
  if (index === -1) return after[0];
  const later = before.slice(index + 1).find((id) => after.includes(id));
  if (later) return later;
  const earlier = before
    .slice(0, index)
    .reverse()
    .find((id) => after.includes(id));
  return earlier ?? null;
}

/** Named items in the alphabetical order of the interface's language (UXC-140). */
export function byName<T extends { name: string }>(items: T[], language: string): T[] {
  const collator = new Intl.Collator(language);
  return [...items].sort((a, b) => collator.compare(a.name, b.name));
}

export type AmountInput = { cents: number } | { problem: "unreadable" | "fraction" };

/**
 * Reads an amount the owner typed, in euros, as whole cents: "1 250,40", "1250.40",
 * "-12" (UXC-310, UXC-320). Empty is unreadable; the caller decides when empty means none.
 */
export function readAmount(text: string): AmountInput {
  const compact = text.replace(/[\s  €]/g, "").replace(/−/g, "-");
  const match = /^(-?)(\d+)(?:[.,](\d+))?$/.exec(compact);
  if (!match) return { problem: "unreadable" };
  const [, sign, units, decimals = ""] = match;
  if (decimals.length > 2) return { problem: "fraction" };
  const cents = Number(units) * 100 + Number(decimals.padEnd(2, "0"));
  return { cents: sign === "-" ? -cents : cents };
}

/** An amount as the owner edits it, in the interface's language, without the currency. */
export function amountForInput(cents: number, language: string): string {
  return new Intl.NumberFormat(language, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    useGrouping: false,
  }).format(cents / 100);
}

/** The field of the account dialog a refusal belongs to. */
export function refusalField(refusal: Refusal): AccountField {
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
    case "no_holder":
    case "holder_repeated":
    case "holder_unknown":
      return "holder_ids";
    case "account_group_unknown":
      return "account_group_id";
    case "bank_unknown":
      return "bank_id";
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

export type ListKind = "account_groups" | "banks" | "holders";

/** The translation key of a refusal's message, for an account or an item of a list. */
export function refusalMessage(refusal: Refusal, kind: "account" | ListKind): string {
  switch (refusal) {
    case "name_empty":
      return "conventions.nameEmpty";
    case "name_too_long":
      return "conventions.nameTooLong";
    case "name_taken":
      return {
        account: "accounts.nameTaken",
        account_groups: "accounts.accountGroupNameTaken",
        banks: "accounts.bankNameTaken",
        holders: "accounts.holderNameTaken",
      }[kind];
    case "account_number_too_long":
      return "accounts.accountNumberTooLong";
    case "account_number_taken":
      return "accounts.accountNumberTaken";
    case "note_too_long":
      return "accounts.noteTooLong";
    case "negative_overdraft_limit":
      return "accounts.negativeOverdraftLimit";
    case "no_holder":
    case "holder_repeated":
      return "accounts.noHolderChosen";
    default:
      return "conventions.changeFailed";
  }
}

/** The owner's local date of the day, as `YYYY-MM-DD` (ACC-150). */
export function today(now: Date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** The message of a failed change of a list's item (ACV-370 to ACV-380; UXC-280). */
export function listFailure(
  error: AccountsError,
  kind: ListKind,
  name: string,
): { key: string; values?: Record<string, string | number> } {
  if (error.code === "refused") return { key: refusalMessage(error.refusals[0], kind) };
  if (error.code === "in_use")
    return { key: "accounts.inUse", values: { name, count: error.account_count } };
  return { key: "conventions.changeFailed" };
}

/** The messages of a refused account, by field; none when the failure is not a refusal. */
export function accountRefusals(
  error: AccountsError,
): Partial<Record<AccountField, string>> | null {
  if (error.code !== "refused") return null;
  const messages: Partial<Record<AccountField, string>> = {};
  for (const refusal of error.refusals) {
    messages[refusalField(refusal)] ??= refusalMessage(refusal, "account");
  }
  return messages;
}
