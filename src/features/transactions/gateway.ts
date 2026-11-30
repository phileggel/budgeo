import type { AccountId, TransactionsError } from "../../bindings";
import { commands } from "../../commands";

const STORAGE_FAILURE: TransactionsError = { code: "storage_failure" };

/**
 * The view `transactions`'s only way to the backend. A failed call of the transactions domain
 * rejects with its `TransactionsError`, or with `{ code: "storage_failure" }` when what came
 * back is not one (the boundary's argument error, a string).
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error) {
      throw error as TransactionsError;
    }
    throw STORAGE_FAILURE;
  }
}

/**
 * Another domain's reading, to name what a transaction holds by its identity
 * (transactions-contract.md): it only fails to be read, which the view shows as UXC-270.
 */
async function read<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch {
    throw STORAGE_FAILURE;
  }
}

export const transactionsGateway = {
  getAccountTransactions: (accountId: AccountId) =>
    call(() => commands.getAccountTransactions(accountId)),
  getPaymentMethods: () => call(() => commands.getPaymentMethods()),
  /** The payees, read under the payees' key: the same reading the view `payees` makes. */
  getPayees: () => read(() => commands.getPayees()),
  /** The category tree, read under the categories' key, as the view `categories` reads it. */
  getCategories: () => read(() => commands.getCategories()),
  /** The accounts, for the account's name and account group, as the view `accounts` reads them. */
  getAccounts: () => read(() => commands.getAccounts()),
};
