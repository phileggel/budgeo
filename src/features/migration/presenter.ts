import type {
  FolderProblem,
  MigrationError,
  MigrationLine,
  MigrationPreview,
  MigrationRefusalReason,
  MigrationResult,
  Refusal,
} from "../../bindings";
import { shownCents } from "../../ui/amounts";

/** The dialog's steps, in order; the last is `review` or `review-erase` (IMV-390). */
export type Step = "files" | "several" | "wordings" | "review";

/** IMV-390: the steps that have something to show; all of them before the folder is read. */
export function stepsOf(preview: MigrationPreview | null): Step[] {
  const steps: Step[] = ["files"];
  if (!preview || preview.choices.length > 0) steps.push("several");
  if (!preview || preview.wordings.length > 0) steps.push("wordings");
  return [...steps, "review"];
}

/** A file the migration needs (IMP-010). */
export type Need = "accounts" | "groups" | "categories" | "payees";

/** What became of a need once the folder is read: its message (IMV-090), or none before. */
export type NeedState = { found: boolean; message: string; values: Record<string, number> } | null;

const PROBLEMS: Partial<Record<FolderProblem, [Need, string]>> = {
  no_account_export: ["accounts", "migration.notInFolder"],
  no_account_group_report: ["groups", "migration.notInFolder"],
  several_account_group_reports: ["groups", "migration.severalInFolder"],
  account_group_report_unreadable: ["groups", "migration.cannotBeRead"],
  no_category_report: ["categories", "migration.notInFolder"],
  several_category_reports: ["categories", "migration.severalInFolder"],
  category_report_unreadable: ["categories", "migration.cannotBeRead"],
  no_payee_export: ["payees", "migration.notInFolder"],
  // A CSV file that is not the payee export: the payee export itself is not there.
  not_a_payee_export: ["payees", "migration.notInFolder"],
  several_payee_exports: ["payees", "migration.severalInFolder"],
  payee_export_unreadable: ["payees", "migration.cannotBeRead"],
};

/** IMV-090: each need of the folder read, `problems` empty when it can be migrated. */
export function needStates(
  problems: FolderProblem[],
  accountExports: number,
  refusedExports: number,
): Record<Need, NeedState> {
  // IMV-440: of a folder that cannot be read, nothing is known.
  const unread = problems.includes("folder_unreadable");
  const of = (need: Need): NeedState => {
    if (unread) return null;
    const problem = problems.map((one) => PROBLEMS[one]).find((one) => one?.[0] === need);
    if (problem) return { found: false, message: problem[1], values: {} };
    if (need !== "accounts") return { found: true, message: "migration.found", values: {} };
    return {
      found: !refusesExports(problems),
      message: refusedExports > 0 ? "migration.accountsFoundRefused" : "migration.accountsFound",
      values: { count: accountExports, refused: refusedExports },
    };
  };
  return {
    accounts: of("accounts"),
    groups: of("groups"),
    categories: of("categories"),
    payees: of("payees"),
  };
}

/** IMV-520, IMV-540: whether the account exports, though found, make the folder unusable. */
export function refusesExports(problems: FolderProblem[]): boolean {
  return problems.includes("no_usable_account_export") || problems.includes("no_transaction");
}

/** IMV-440, IMV-450, IMV-520, IMV-540: what is said of a folder that cannot be migrated. */
export function folderMessages(problems: FolderProblem[]): string[] {
  const messages = [];
  if (problems.includes("folder_unreadable")) messages.push("migration.folderUnreadable");
  if (problems.includes("no_usable_account_export")) messages.push("migration.noUsable");
  if (problems.includes("no_transaction")) messages.push("migration.noTransaction");
  if (problems.some((problem) => PROBLEMS[problem])) messages.push("migration.addFiles");
  return messages;
}

/** IMV-150, IMV-490: the message of a migration refused, or that could not finish. */
export function failureMessage(error: MigrationError): string {
  return error.code === "folder_changed" || error.code === "folder_unusable"
    ? "migration.folderChanged"
    : "migration.couldNotFinish";
}

/** IMV-530, IMP-365: the message of a new investment's name refused. */
export function nameMessage(refusal: Refusal): string {
  switch (refusal) {
    case "name_empty":
      return "common.nameEmpty";
    case "name_too_long":
      return "common.nameTooLong";
    default:
      return "accounts.nameTaken";
  }
}

/** IMV-160: the translation key and values that name a refused item by its line. */
export function refusalPlace(at: MigrationLine): [string, { line: number }] {
  switch (at.file) {
    case "category_report":
      return ["migration.atCategoryReport", { line: at.line }];
    case "payee_export":
      return ["migration.atPayeeExport", { line: at.line }];
  }
}

/** IMV-110: the translation key of a refusal's reason, with its values. */
export function refusalMessage(
  reason: MigrationRefusalReason,
): [string] | [string, { line: number }] {
  switch (reason.code) {
    case "unreadable":
      return ["migration.unreadable", { line: reason.line }];
    case "file_unreadable":
      return ["migration.fileUnreadable"];
    case "not_an_account_export":
      return ["migration.notAnAccountExport"];
    case "name_repeated":
      return ["migration.nameRepeated"];
    case "invalid_transaction":
      return ["migration.invalidTransaction", { line: reason.line }];
    case "name_empty":
      return ["migration.nameEmpty"];
    case "name_too_long":
      return ["migration.nameTooLong"];
    case "account_group_refused":
      return ["migration.accountGroupRefused"];
    case "category_name_repeated":
      return ["migration.categoryNameRepeated"];
    case "too_deep":
      return ["migration.tooDeep"];
    case "category_group_refused":
      return ["migration.categoryGroupRefused"];
    case "payee_name_repeated":
      return ["migration.payeeNameRepeated"];
    case "note_too_long":
      return ["migration.noteTooLong"];
  }
}

/** A translation key with its count. */
type Counted = [string, number];

/**
 * IMV-100: what the migration brought: each line's translation key, and its parts' keys with
 * their counts; a part whose count is zero is left out, and a line with no part too.
 */
export function summaryLines(result: MigrationResult): [string, Record<string, Counted | null>][] {
  const part = (key: string, count: number): Counted | null => (count > 0 ? [key, count] : null);
  const payees = part("migration.donePayees", result.payees_created);
  const lines: [string, Record<string, Counted | null>][] = [
    [
      "migration.doneAccountsLine",
      {
        accounts: part("migration.doneAccounts", result.accounts_created),
        investments: part("migration.doneInvestments", result.investments.length),
        groups: part("migration.doneGroups", result.account_groups),
        sorted: part("migration.doneSorted", result.accounts_to_sort),
      },
    ],
    [
      result.categories_created > 0 && payees ? "migration.doneBoth" : "migration.doneOne",
      { categories: part("migration.doneCategories", result.categories_created), payees },
    ],
    [
      "migration.doneTransactionsLine",
      {
        transactions: part("migration.doneTransactions", result.transactions_created),
        transfers: part("migration.doneTransfers", result.transfers_created),
      },
    ],
    [
      "migration.doneOne",
      { categories: part("migration.donePlain", result.moves_left_plain), payees: null },
    ],
  ];
  return lines.filter(([, parts]) => Object.values(parts).some(Boolean));
}

/** An amount in euros as text, with its sign, for an option of a drop-down field. */
export function amountText(amount: number, language: string): string {
  return new Intl.NumberFormat(language, {
    style: "currency",
    currency: "EUR",
    signDisplay: "exceptZero",
  }).format(shownCents(amount) / 100);
}
