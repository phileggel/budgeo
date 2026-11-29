import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountsOverview } from "../../bindings";
import { accountsGateway } from "./gateway";

export type AccountsState =
  | { status: "loading" }
  | { status: "failed" }
  | {
      status: "ready";
      overview: AccountsOverview;
      lists: AccountLists;
      /** A later reading failed: what is shown may be out of date (UXC-270). */
      stale?: boolean;
    };

/**
 * The accounts and the lists of the view `accounts`: on its first start Budgeo creates the
 * first account groups and holder in the interface's language (ACV-010, ACC-030); the view
 * reads again after each change the backend notifies.
 */
export function useAccounts(): { state: AccountsState; reload: () => Promise<void> } {
  const { i18n } = useTranslation();
  const [state, setState] = useState<AccountsState>({ status: "loading" });
  // The latest reading wins: an older one that arrives later is dropped.
  const latest = useRef(0);

  const read = useCallback(async (): Promise<AccountsState> => {
    try {
      const [overview, lists] = await Promise.all([
        accountsGateway.getAccounts(),
        accountsGateway.getAccountLists(),
      ]);
      return { status: "ready", overview, lists };
    } catch {
      return { status: "failed" };
    }
  }, []);

  /** Reads again; once shown, the accounts stay shown when a later reading fails. */
  const apply = useCallback(
    async (first: boolean) => {
      const ticket = ++latest.current;
      const next = await read();
      if (ticket !== latest.current) return;
      setState((shown) =>
        next.status === "failed" && !first && shown.status === "ready"
          ? { ...shown, stale: true }
          : next,
      );
    },
    [read],
  );

  const reload = useCallback(async () => {
    await apply(false);
  }, [apply]);

  // ACC-030 takes the language Budgeo starts in; a later change of language starts nothing.
  const startLanguage = useRef(i18n.language);

  useEffect(() => {
    // A result that arrives after the view is gone is ignored.
    let active = true;
    let unlisten: (() => void) | undefined;
    const language = startLanguage.current.startsWith("fr") ? "fr" : "en";
    (async () => {
      try {
        await accountsGateway.prepareFirstStart(language);
      } catch {
        // The reading below says whether the accounts can be read.
      }
      if (active) await apply(true);
    })();
    accountsGateway
      .onAccountsChanged(() => {
        if (active) void apply(false);
      })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(() => {});
    return () => {
      active = false;
      latest.current++;
      unlisten?.();
    };
  }, [apply]);

  return { state, reload };
}

/** The changes the view `accounts` asks of the backend; each rejects with its AccountsError. */
export function useAccountActions() {
  return accountsGateway;
}
