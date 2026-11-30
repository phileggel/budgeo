import { QueryClient, type QueryKey } from "@tanstack/react-query";
import type { Changes } from "../../bindings";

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

/** Every reading's key, by domain: a domain's facts make all its readings stale. */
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
};

/**
 * The keys a window event's changes make stale (ADR-002), in one place: each domain's facts
 * name that domain's readings; `null` when changes were lost, so everything is read again.
 */
export function staleKeys(changes: Changes): QueryKey[] | null {
  if (changes.everything) return null;
  const keys: QueryKey[] = [];
  for (const change of changes.changes) {
    switch (change.domain) {
      case "accounts":
        keys.push(queryKeys.accounts.all);
        break;
      case "categories":
        keys.push(queryKeys.categories.all);
        break;
      case "payees":
        keys.push(queryKeys.payees.all);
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
