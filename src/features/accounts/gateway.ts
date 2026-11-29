import { listen } from "@tauri-apps/api/event";
import type { AccountsError, Changes } from "../../bindings";
import { CHANGES, commands } from "../../commands";

/**
 * The view `accounts`'s only way to the backend. A failed call rejects with the backend's
 * `AccountsError`, or with `{ code: "storage_failure" }` when what came back is not one.
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    throw asAccountsError(error);
  }
}

function asAccountsError(error: unknown): AccountsError {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error as AccountsError;
  }
  return { code: "storage_failure" };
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
  changeAccount: (id: string, account: Parameters<typeof commands.changeAccount>[1]) =>
    call(() => commands.changeAccount(id, account)),
  reorderAccount: (id: string, position: number) =>
    call(() => commands.reorderAccount(id, position)),
  closeAccount: (id: string) => call(() => commands.closeAccount(id)),
  reopenAccount: (id: string) => call(() => commands.reopenAccount(id)),
  /**
   * Calls `onChange` when the core's changes touch the accounts, or when some were lost
   * (ADR-002); returns the unlisten.
   */
  onAccountsChanged: (onChange: () => void): Promise<() => void> =>
    listen<Changes>(CHANGES, ({ payload }) => {
      if (payload.everything || payload.changes.some((change) => change.domain === "accounts"))
        onChange();
    }),
};
