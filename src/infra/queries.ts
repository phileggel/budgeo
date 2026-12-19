import { QueryClient, type QueryKey } from "@tanstack/react-query";
import type { AccountId, Changes } from "../bindings";

/**
 * The window's cache of what it read from the backend (ADR-002). A reading stays until the
 * core's changes make it stale: no reading again on a timer, a focus or a failed attempt.
 */
export function makeQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false },
      mutations: { retry: false },
    },
  });
}

/**
 * Every reading's key, by domain. A domain's facts make its readings stale; a fact that carries
 * an account makes stale only that account's transactions.
 */
export const queryKeys = {
  /** Budgeo's first start (ACC-030): read once, and no change makes it stale. */
  firstStart: ["first-start"] as const,
  accounts: {
    all: ["accounts"] as const,
    overview: ["accounts", "overview"] as const,
    lists: ["accounts", "lists"] as const,
  },
  categories: { all: ["categories"] as const },
  payees: { all: ["payees"] as const },
  transactions: {
    all: ["transactions"] as const,
    paymentMethods: ["transactions", "payment-methods"] as const,
    /** Every account's transactions (TRX-080): the prefix of each account's key. */
    accounts: ["transactions", "account"] as const,
    account: (accountId: AccountId) => ["transactions", "account", accountId] as const,
  },
};

/**
 * The keys a window event's changes make stale (ADR-002), in one place: each domain's facts
 * name that domain's readings, and an account's facts only that account's transactions; `null`
 * when changes were lost, so everything is read again. The transactions reading holds
 * identities, whose names the payees, categories and payment methods readings give: a
 * renamed payee, category or payment method leaves it as it is.
 */
export function staleKeys(changes: Changes): QueryKey[] | null {
  if (changes.everything) return null;
  const keys: QueryKey[] = [];
  for (const change of changes.changes) {
    switch (change.domain) {
      case "accounts":
        keys.push(queryKeys.accounts.all);
        // The account's transactions show its balances (ACC-330, ACC-340).
        if (change.account_id != null) keys.push(queryKeys.transactions.account(change.account_id));
        break;
      case "categories":
        keys.push(queryKeys.categories.all);
        break;
      case "payees":
        keys.push(queryKeys.payees.all);
        // A merge gives the payee kept to transactions in any account (TRX-070).
        if (change.facts.includes("payees_merged")) keys.push(queryKeys.transactions.accounts);
        break;
      case "transactions":
        if (change.account_id == null) {
          // A payment method's change: the transactions hold it by its identity (TRX-150 to
          // TRX-170).
          keys.push(queryKeys.transactions.paymentMethods);
          // Transfers linked between accounts (IMP-310): every account's transactions.
          // So does Budgeo emptied (IMP-016).
          if (change.facts.includes("transfers_linked") || change.facts.includes("budgeo_emptied"))
            keys.push(queryKeys.transactions.accounts);
        }
        // The balances (ACC-330, ACC-340) and the transaction counts (PAY-090, TRX-180) come
        // from them.
        else
          keys.push(
            queryKeys.transactions.account(change.account_id),
            queryKeys.accounts.all,
            queryKeys.payees.all,
            queryKeys.transactions.paymentMethods,
          );
        break;
      default: {
        // A new domain in the bindings fails here until its facts name their keys.
        const unknown: never = change;
        throw new Error(`no readings for the change ${JSON.stringify(unknown)}`);
      }
    }
  }
  return keys;
}

/** Whether a reading may become stale: the first start never does. */
export function canBeStale(queryKey: QueryKey): boolean {
  return queryKey[0] !== queryKeys.firstStart[0];
}
