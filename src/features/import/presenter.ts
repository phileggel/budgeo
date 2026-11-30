import type { ImportError, ImportRefusalReason, ImportResult } from "../../bindings";

/** IMV-090, IMV-120: the message of a folder the import refused; null for any other failure. */
export function refusedFolderMessage(error: ImportError): string | null {
  switch (error.code) {
    case "folder_unreadable":
      return "import.folderUnreadable";
    case "no_account_export":
      return "import.noAccountExport";
    case "no_account_group_report":
      return "import.noAccountGroupReport";
    case "several_account_group_reports":
      return "import.severalAccountGroupReports";
    case "no_folder_chosen":
      return "import.noFolder";
    default:
      return null;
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
    case "name_empty":
      return ["import.nameEmpty"];
    case "name_too_long":
      return ["import.nameTooLong"];
    case "creation_failed":
      return ["conventions.changeFailed"];
  }
}

/** IMV-100: what the import brought, each part's translation key with its count. */
export function summaryParts(result: ImportResult): Record<string, [string, number]> {
  return {
    imported: ["import.imported", result.created_open],
    groups: ["import.groupsCreated", result.account_groups_created],
    sorted: ["import.sorted", result.created_to_sort],
    there: ["import.alreadyThere", result.already_there],
  };
}
