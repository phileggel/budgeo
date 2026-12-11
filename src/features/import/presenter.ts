import type {
  ImportError,
  ImportLine,
  ImportRefusalReason,
  ImportResult,
  NotLinkedTransaction,
} from "../../bindings";

/**
 * IMV-090, IMV-120, IMV-150: the message of an import refused or that could not finish. A
 * failure that is not an `ImportError` reaches the view as `storage_failure` (the gateway).
 */
export function failureMessage(error: ImportError): string {
  switch (error.code) {
    case "folder_unreadable":
      return "import.folderUnreadable";
    case "no_account_export":
      return "import.noAccountExport";
    case "no_account_group_report":
      return "import.noAccountGroupReport";
    case "several_account_group_reports":
      return "import.severalAccountGroupReports";
    case "account_group_report_unreadable":
      return "import.accountGroupReportUnreadable";
    case "no_category_report":
      return "import.noCategoryReport";
    case "several_category_reports":
      return "import.severalCategoryReports";
    case "category_report_unreadable":
      return "import.categoryReportUnreadable";
    case "no_payee_export":
      return "import.noPayeeExport";
    case "several_payee_exports":
      return "import.severalPayeeExports";
    case "payee_export_unreadable":
      return "import.payeeExportUnreadable";
    case "not_a_payee_export":
      return "import.notAPayeeExport";
    case "no_folder_chosen":
      return "import.noFolder";
    case "storage_failure":
      return "import.couldNotFinish";
  }
}

/** IMV-160: the translation key and values that name a refused item by its line. */
export function refusalPlace(at: ImportLine): [string, { line: number }] {
  switch (at.file) {
    case "category_report":
      return ["import.atCategoryReport", { line: at.line }];
    case "payee_export":
      return ["import.atPayeeExport", { line: at.line }];
  }
}

/** IMV-110: the translation key of a refusal's reason, with its values. */
export function refusalMessage(reason: ImportRefusalReason): [string] | [string, { line: number }] {
  switch (reason.code) {
    case "unreadable":
      return ["import.unreadable", { line: reason.line }];
    case "file_unreadable":
      return ["import.fileUnreadable"];
    case "not_an_account_export":
      return ["import.notAnAccountExport"];
    case "name_repeated":
      return ["import.nameRepeated"];
    case "invalid_transaction":
      return ["import.invalidTransaction", { line: reason.line }];
    case "name_empty":
      return ["import.nameEmpty"];
    case "name_too_long":
      return ["import.nameTooLong"];
    case "account_group_refused":
      return ["import.accountGroupRefused"];
    case "category_name_repeated":
      return ["import.categoryNameRepeated"];
    case "too_deep":
      return ["import.tooDeep"];
    case "category_group_refused":
      return ["import.categoryGroupRefused"];
    case "payee_name_repeated":
      return ["import.payeeNameRepeated"];
    case "note_too_long":
      return ["import.noteTooLong"];
  }
}

/**
 * IMV-100: what the import brought, one line per kind of item: the line's translation key,
 * and each part's translation key with its count.
 */
export function summaryLines(result: ImportResult): [string, Record<string, [string, number]>][] {
  return [
    [
      "import.summary",
      {
        imported: ["import.imported", result.created_open],
        groups: ["import.groupsCreated", result.account_groups_created],
        sorted: ["import.sorted", result.created_to_sort],
        there: ["import.alreadyThere", result.already_there],
      },
    ],
    [
      "import.summaryCategories",
      {
        categories: ["import.categoriesImported", result.categories_created],
        categoriesThere: ["import.categoriesAlreadyThere", result.categories_already_there],
      },
    ],
    [
      "import.summaryPayees",
      {
        payees: ["import.payeesImported", result.payees_created],
        withCategory: ["import.withCategory", result.payees_created_with_default_category],
        payeesThere: ["import.alreadyThere", result.payees_already_there],
      },
    ],
    [
      "import.summaryTransactions",
      {
        transactions: ["import.transactionsImported", result.transactions_imported],
        accounts: ["import.inAccounts", result.accounts_with_imported_transactions],
      },
    ],
  ];
}

/**
 * IMV-260: the parts of the line of the accounts that already had their transactions, when at
 * least one was replaced; none otherwise, where IMV-170 holds.
 */
export function replacedParts(result: ImportResult): Record<string, [string, number]> | null {
  const left = result.accounts_with_transactions_already_there;
  const replaced = result.accounts_with_transactions_replaced;
  if (replaced === 0) return null;
  return {
    accounts: ["import.hadTransactionsAccounts", left + replaced],
    replaced: ["import.replaced", replaced],
    left: ["import.left", left],
  };
}

/**
 * IMV-200: the transfers not linked, by account name in the alphabetical order of the
 * interface's language (UXC-140), then by transaction date.
 */
export function notLinkedInOrder(
  notLinked: NotLinkedTransaction[],
  language: string,
): NotLinkedTransaction[] {
  const collator = new Intl.Collator(language);
  return [...notLinked].sort(
    (a, b) =>
      collator.compare(a.account_name, b.account_name) ||
      a.transaction_date.localeCompare(b.transaction_date),
  );
}
