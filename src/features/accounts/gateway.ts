import type { AccountsError, TransactionsError } from "../../bindings";
import { commands } from "../../commands";

/**
 * The view `accounts`'s only way to the backend. A failed call rejects with the backend's
 * `AccountsError`, or with `{ code: "storage_failure" }` when what came back is not one.
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    throw typed<AccountsError>(error, { code: "storage_failure" });
  }
}

/** The payment methods' calls (ACV-550): a failed one rejects with a `TransactionsError`. */
async function callTransactions<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    throw typed<TransactionsError>(error, { code: "storage_failure" });
  }
}

/** The backend's typed error, or `otherwise` when what came back is not one. */
function typed<E>(error: unknown, otherwise: E): E {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error as E;
  }
  return otherwise;
}

export const accountsGateway = {
  prepareFirstStart: (language: "fr" | "en") => call(() => commands.prepareFirstStart(language)),
  getAccounts: () => call(() => commands.getAccounts()),
  getAccountLists: () => call(() => commands.getAccountLists()),
  createAccountGroup: (name: string) => call(() => commands.createAccountGroup(name)),
  renameAccountGroup: (id: string, name: string) =>
    call(() => commands.renameAccountGroup(id, name)),
  reorderAccountGroup: (id: string, position: number) =>
    call(() => commands.reorderAccountGroup(id, position)),
  deleteAccountGroup: (id: string) => call(() => commands.deleteAccountGroup(id)),
  createBank: (name: string) => call(() => commands.createBank(name)),
  renameBank: (id: string, name: string) => call(() => commands.renameBank(id, name)),
  deleteBank: (id: string) => call(() => commands.deleteBank(id)),
  createHolder: (name: string) => call(() => commands.createHolder(name)),
  renameHolder: (id: string, name: string) => call(() => commands.renameHolder(id, name)),
  deleteHolder: (id: string) => call(() => commands.deleteHolder(id)),
  createAccount: (account: Parameters<typeof commands.createAccount>[0]) =>
    call(() => commands.createAccount(account)),
  checkAccount: (id: string | null, account: Parameters<typeof commands.checkAccount>[1]) =>
    call(() => commands.checkAccount(id, account)),
  changeAccount: (id: string, account: Parameters<typeof commands.changeAccount>[1]) =>
    call(() => commands.changeAccount(id, account)),
  reorderAccount: (id: string, position: number) =>
    call(() => commands.reorderAccount(id, position)),
  closeAccount: (id: string) => call(() => commands.closeAccount(id)),
  reopenAccount: (id: string) => call(() => commands.reopenAccount(id)),
  setValuation: (id: string, amount: number, date: string) =>
    call(() => commands.setValuation(id, amount, date)),
  checkValuation: (id: string, amount: number) => call(() => commands.checkValuation(id, amount)),
  removeValuation: (id: string) => call(() => commands.removeValuation(id)),
  getPaymentMethods: () => callTransactions(() => commands.getPaymentMethods()),
  createPaymentMethod: (name: string) => callTransactions(() => commands.createPaymentMethod(name)),
  renamePaymentMethod: (id: string, name: string) =>
    callTransactions(() => commands.renamePaymentMethod(id, name)),
  deletePaymentMethod: (id: string) => callTransactions(() => commands.deletePaymentMethod(id)),
};
