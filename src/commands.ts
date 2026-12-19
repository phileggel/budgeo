// The backend's commands, written by hand in the shape tauri-specta generates (ADR-001):
// replaced by the generated calls once tauri-specta lists commands on Tauri 3 (#15).
// The accounts commands are those of docs/contracts/accounts-contract.md, argument names
// included; a failed command rejects with its AccountsError. The newer-version commands are
// the view `shell`'s (SHV-100 to SHV-140); one that fails rejects with its NewerVersionError.
// The categories commands are those of docs/contracts/categories-contract.md; a failed one
// rejects with its CategoriesError. The payees commands are those of
// docs/contracts/payees-contract.md; a failed one rejects with its PayeesError. The migration's
// commands are in the accounts contract; one that fails rejects with its MigrationError. The
// transactions commands are those of docs/contracts/transactions-contract.md; a failed one
// rejects with its TransactionsError.
import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AccountGroupId,
  AccountId,
  AccountLists,
  AccountsOverview,
  AccountTransactions,
  AccountValues,
  Amount,
  AppInfo,
  BankId,
  CategoryId,
  CategoryNode,
  DownloadProgress,
  HolderId,
  Language,
  MigrationAnswers,
  MigrationPreview,
  MigrationProgress,
  MigrationResult,
  NewAccount,
  NewerVersion,
  PayeeId,
  PayeeSummary,
  PayeeValues,
  PaymentMethodId,
  PaymentMethodSummary,
  Place,
} from "./bindings";

export const commands = {
  appInfo: (): Promise<AppInfo> => invoke("app_info"),
  checkForNewerVersion: (): Promise<NewerVersion | null> => invoke("check_for_newer_version"),
  receiveNewerVersion: (onProgress: (progress: DownloadProgress) => void): Promise<null> =>
    invoke("receive_newer_version", { on_progress: new Channel(onProgress) }),
  installNewerVersion: (): Promise<null> => invoke("install_newer_version"),
  chooseMigrationFolder: (): Promise<string | null> => invoke("choose_migration_folder"),
  previewMigration: (
    language: Language,
    onProgress: (progress: MigrationProgress) => void,
  ): Promise<MigrationPreview> =>
    invoke("preview_migration", { language, on_progress: new Channel(onProgress) }),
  previewMigrationAnswers: (
    language: Language,
    answers: MigrationAnswers,
  ): Promise<MigrationPreview> => invoke("preview_migration_answers", { language, answers }),
  migrateFormerSoftware: (
    language: Language,
    answers: MigrationAnswers,
    erase: boolean,
    onProgress: (progress: MigrationProgress) => void,
  ): Promise<MigrationResult> =>
    invoke("migrate_former_software", {
      language,
      answers,
      erase,
      on_progress: new Channel(onProgress),
    }),
  prepareFirstStart: (language: Language): Promise<null> =>
    invoke("prepare_first_start", { language }),
  getAccounts: (): Promise<AccountsOverview> => invoke("get_accounts"),
  getAccountLists: (): Promise<AccountLists> => invoke("get_account_lists"),
  createAccountGroup: (name: string): Promise<AccountGroupId> =>
    invoke("create_account_group", { name }),
  renameAccountGroup: (accountGroupId: AccountGroupId, name: string): Promise<null> =>
    invoke("rename_account_group", { account_group_id: accountGroupId, name }),
  reorderAccountGroup: (accountGroupId: AccountGroupId, position: number): Promise<null> =>
    invoke("reorder_account_group", { account_group_id: accountGroupId, position }),
  deleteAccountGroup: (accountGroupId: AccountGroupId): Promise<null> =>
    invoke("delete_account_group", { account_group_id: accountGroupId }),
  createBank: (name: string): Promise<BankId> => invoke("create_bank", { name }),
  renameBank: (bankId: BankId, name: string): Promise<null> =>
    invoke("rename_bank", { bank_id: bankId, name }),
  deleteBank: (bankId: BankId): Promise<null> => invoke("delete_bank", { bank_id: bankId }),
  createHolder: (name: string): Promise<HolderId> => invoke("create_holder", { name }),
  renameHolder: (holderId: HolderId, name: string): Promise<null> =>
    invoke("rename_holder", { holder_id: holderId, name }),
  deleteHolder: (holderId: HolderId): Promise<null> =>
    invoke("delete_holder", { holder_id: holderId }),
  createAccount: (account: NewAccount): Promise<AccountId> => invoke("create_account", { account }),
  checkAccount: (accountId: AccountId | null, account: AccountValues): Promise<null> =>
    invoke("check_account", { account_id: accountId, account }),
  changeAccount: (accountId: AccountId, account: AccountValues): Promise<null> =>
    invoke("change_account", { account_id: accountId, account }),
  reorderAccount: (accountId: AccountId, position: number): Promise<null> =>
    invoke("reorder_account", { account_id: accountId, position }),
  closeAccount: (accountId: AccountId): Promise<null> =>
    invoke("close_account", { account_id: accountId }),
  reopenAccount: (accountId: AccountId): Promise<null> =>
    invoke("reopen_account", { account_id: accountId }),
  setValuation: (accountId: AccountId, amount: Amount, valuationDate: string): Promise<null> =>
    invoke("set_valuation", { account_id: accountId, amount, valuation_date: valuationDate }),
  checkValuation: (accountId: AccountId, amount: Amount): Promise<null> =>
    invoke("check_valuation", { account_id: accountId, amount }),
  removeValuation: (accountId: AccountId): Promise<null> =>
    invoke("remove_valuation", { account_id: accountId }),
  getCategories: (): Promise<CategoryNode[]> => invoke("get_categories"),
  createCategory: (name: string, place: Place): Promise<CategoryId> =>
    invoke("create_category", { name, place }),
  renameCategory: (categoryId: CategoryId, name: string): Promise<null> =>
    invoke("rename_category", { category_id: categoryId, name }),
  reorderCategory: (categoryId: CategoryId, position: number): Promise<null> =>
    invoke("reorder_category", { category_id: categoryId, position }),
  moveCategory: (categoryId: CategoryId, place: Place): Promise<null> =>
    invoke("move_category", { category_id: categoryId, place }),
  deleteCategory: (categoryId: CategoryId): Promise<null> =>
    invoke("delete_category", { category_id: categoryId }),
  getPayees: (): Promise<PayeeSummary[]> => invoke("get_payees"),
  createPayee: (payee: PayeeValues): Promise<PayeeId> => invoke("create_payee", { payee }),
  changePayee: (payeeId: PayeeId, payee: PayeeValues): Promise<null> =>
    invoke("change_payee", { payee_id: payeeId, payee }),
  mergePayee: (payeeId: PayeeId, keptPayeeId: PayeeId): Promise<null> =>
    invoke("merge_payee", { payee_id: payeeId, kept_payee_id: keptPayeeId }),
  deletePayee: (payeeId: PayeeId): Promise<null> => invoke("delete_payee", { payee_id: payeeId }),
  getAccountTransactions: (accountId: AccountId): Promise<AccountTransactions> =>
    invoke("get_account_transactions", { account_id: accountId }),
  getPaymentMethods: (): Promise<PaymentMethodSummary[]> => invoke("get_payment_methods"),
  createPaymentMethod: (name: string): Promise<PaymentMethodId> =>
    invoke("create_payment_method", { name }),
  renamePaymentMethod: (paymentMethodId: PaymentMethodId, name: string): Promise<null> =>
    invoke("rename_payment_method", { payment_method_id: paymentMethodId, name }),
  deletePaymentMethod: (paymentMethodId: PaymentMethodId): Promise<null> =>
    invoke("delete_payment_method", { payment_method_id: paymentMethodId }),
};

/** The event the core's changes reach the window by (ADR-002): its payload is `Changes`. */
export const CHANGES = "changes";
