import type {
  FolderProblem,
  MigrationError,
  MigrationLine,
  MigrationRefusalReason,
  MigrationResult,
} from "../../bindings";

const PROBLEMS: Record<FolderProblem, string> = {
  folder_unreadable: "migration.folderUnreadable",
  no_account_export: "migration.noAccountExport",
  no_usable_account_export: "migration.noUsableAccountExport",
  no_account_group_report: "migration.noAccountGroupReport",
  several_account_group_reports: "migration.severalAccountGroupReports",
  account_group_report_unreadable: "migration.accountGroupReportUnreadable",
  no_category_report: "migration.noCategoryReport",
  several_category_reports: "migration.severalCategoryReports",
  category_report_unreadable: "migration.categoryReportUnreadable",
  no_payee_export: "migration.noPayeeExport",
  several_payee_exports: "migration.severalPayeeExports",
  payee_export_unreadable: "migration.payeeExportUnreadable",
  not_a_payee_export: "migration.notAPayeeExport",
};

/**
 * IMV-090, IMV-150, IMV-490: the messages of a migration refused or that could not finish, one
 * for each problem of the folder. A failure that is not a `MigrationError` reaches the view as
 * `storage_failure` (the gateway).
 */
export function failureMessages(error: MigrationError): string[] {
  switch (error.code) {
    case "folder_unusable":
      return error.problems.map((problem) => PROBLEMS[problem]);
    case "folder_changed":
      return ["migration.folderChanged"];
    case "not_empty":
      return ["migration.notEmpty"];
    case "no_folder_chosen":
      return ["migration.noFolder"];
    case "storage_failure":
      return ["migration.couldNotFinish"];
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

/**
 * IMV-100: what the migration brought, one line per kind of item: the line's translation key,
 * and each part's translation key with its count.
 */
export function summaryLines(
  result: MigrationResult,
): [string, Record<string, [string, number]>][] {
  return [
    [
      "migration.summary",
      {
        imported: ["migration.imported", result.accounts_created],
        groups: ["migration.inGroups", result.account_groups],
        sorted: ["migration.sorted", result.accounts_to_sort],
      },
    ],
    [
      "migration.summaryCategories",
      { categories: ["migration.categoriesImported", result.categories_created] },
    ],
    ["migration.summaryPayees", { payees: ["migration.payeesImported", result.payees_created] }],
    [
      "migration.summaryTransactions",
      { transactions: ["migration.transactionsImported", result.transactions_created] },
    ],
  ];
}
