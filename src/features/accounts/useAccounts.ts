import { useMutation, useQuery } from "@tanstack/react-query";
import { useCallback, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import type {
  AccountLists,
  AccountsError,
  AccountsOverview,
  AccountValues,
  PaymentMethodSummary,
  TransactionsError,
} from "../../bindings";
import { queryKeys } from "../../infra/queries";
import { accountsGateway } from "./gateway";
import {
  type AccountField,
  accountRefusals,
  type ListKind,
  listFailure,
  valueRefusal,
} from "./presenter";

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
 * The accounts and the lists of the view `accounts`, from the window's cache (ADR-002): on its
 * first start Budgeo creates the first account groups and holder in the interface's language
 * (ACV-010, ACC-030); the core's changes then mark the readings stale, and they are read again.
 */
export function useAccounts(): { state: AccountsState; reload: () => Promise<void> } {
  const { i18n } = useTranslation();
  // ACC-030 takes the language Budgeo starts in; a later change of language starts nothing.
  const startLanguage = useRef(i18n.language);
  const language = startLanguage.current.startsWith("fr") ? "fr" : "en";
  const firstStart = useQuery({
    queryKey: queryKeys.firstStart,
    // It never fails here: a failed first start shows in the readings below, which fail too.
    queryFn: () => accountsGateway.prepareFirstStart(language).catch(() => null),
  });
  const ready = firstStart.isSuccess;
  const overview = useQuery({
    queryKey: queryKeys.accounts.overview,
    queryFn: accountsGateway.getAccounts,
    enabled: ready,
  });
  const lists = useQuery({
    queryKey: queryKeys.accounts.lists,
    queryFn: accountsGateway.getAccountLists,
    enabled: ready,
  });

  const reload = useCallback(async () => {
    await Promise.all([overview.refetch(), lists.refetch()]);
  }, [overview.refetch, lists.refetch]);

  let state: AccountsState;
  if (overview.data && lists.data) {
    // Once shown, the accounts stay shown when a later reading fails.
    state = {
      status: "ready",
      overview: overview.data,
      lists: lists.data,
      stale: overview.isError || lists.isError,
    };
  } else if (overview.isError || lists.isError) {
    state = { status: "failed" };
  } else {
    state = { status: "loading" };
  }
  return { state, reload };
}

/**
 * The view's changes to accounts (ACV-090 to ACV-120): each a mutation that resolves to null
 * when made, or to its message; the core's changes then bring the view up to date (ADR-002).
 */
export function useAccountWrites() {
  const reorder = useMutation({
    mutationFn: (args: { id: string; position: number }) =>
      accountsGateway.reorderAccount(args.id, args.position),
  }).mutateAsync;
  const close = useMutation({
    mutationFn: (id: string) => accountsGateway.closeAccount(id),
  }).mutateAsync;
  const reopen = useMutation({
    mutationFn: (id: string) => accountsGateway.reopenAccount(id),
  }).mutateAsync;
  return useMemo(() => {
    const made = (run: Promise<unknown>): Promise<ListFailure> =>
      run.then(
        () => null,
        () => ({ key: "common.changeFailed" }),
      );
    return {
      reorderAccount: (id: string, position: number) => made(reorder({ id, position })),
      closeAccount: (id: string) => made(close(id)),
      reopenAccount: (id: string) => made(reopen(id)),
    };
  }, [reorder, close, reopen]);
}

/** What a refused account form says: each refused field's message key, or a failure. */
export type AccountSaveResult =
  | { saved: true; created?: string }
  | { saved: false; refusals: Partial<Record<AccountField, string>> | null };

/**
 * Checks an account's values as creating it (no id) or changing it would, saving nothing
 * (UXC-190): the refusals mapped to their fields, none when the core refuses nothing or
 * cannot be asked.
 */
export function useAccountCheck() {
  return async (
    id: string | undefined,
    values: AccountValues,
  ): Promise<Partial<Record<AccountField, string>>> => {
    try {
      await accountsGateway.checkAccount(id ?? null, values);
      return {};
    } catch (error) {
      return accountRefusals(error as AccountsError) ?? {};
    }
  };
}

/** Creates or changes an account (ACV-040, ACV-060), its refusals mapped to their fields. */
export function useAccountSave() {
  const create = useMutation({
    mutationFn: (values: AccountValues) => accountsGateway.createAccount(values),
  });
  const change = useMutation({
    mutationFn: (args: { id: string; values: AccountValues }) =>
      accountsGateway.changeAccount(args.id, args.values),
  });
  return async (id: string | undefined, values: AccountValues): Promise<AccountSaveResult> => {
    try {
      if (id) {
        await change.mutateAsync({ id, values });
        return { saved: true };
      }
      return { saved: true, created: await create.mutateAsync(values) };
    } catch (error) {
      return { saved: false, refusals: accountRefusals(error as AccountsError) };
    }
  };
}

/** What saving an investment account's value says: its message key when refused, or a failure. */
export type ValueSaveResult = { saved: true } | { saved: false; refusal: string | null };

/** Gives an investment account a value, or removes the one it has (ACV-590, ACV-600). */
export function useValueWrites() {
  const set = useMutation({
    mutationFn: (args: { id: string; amount: number; date: string }) =>
      accountsGateway.setValuation(args.id, args.amount, args.date),
  });
  const remove = useMutation({
    mutationFn: (id: string) => accountsGateway.removeValuation(id),
  });
  const result = (run: Promise<unknown>): Promise<ValueSaveResult> =>
    run.then(
      () => ({ saved: true as const }),
      (error) => ({ saved: false as const, refusal: valueRefusal(error as AccountsError) }),
    );
  return {
    save: (id: string, amount: number, date: string) =>
      result(set.mutateAsync({ id, amount, date })),
    remove: (id: string) => result(remove.mutateAsync(id)),
    /** The refusal of a value whose date cannot be read, saving nothing (UXC-190). */
    check: (id: string, amount: number): Promise<string | null> =>
      accountsGateway.checkValuation(id, amount).then(
        () => null,
        (error) => valueRefusal(error as AccountsError),
      ),
  };
}

/** The payment methods of the lists dialog's fourth tab, as read (ACV-550; UXC-260, UXC-270). */
export type PaymentMethodsState =
  | { status: "loading" }
  | { status: "failed"; retry: () => Promise<unknown> }
  | { status: "ready"; methods: PaymentMethodSummary[] };

/**
 * The payment methods, each with its transaction count; the payment methods' changes make them
 * stale (ADR-002). Once shown, they stay shown when a later reading fails.
 */
export function usePaymentMethods(): PaymentMethodsState {
  const methods = useQuery({
    queryKey: queryKeys.transactions.paymentMethods,
    queryFn: accountsGateway.getPaymentMethods,
  });
  if (methods.data) return { status: "ready", methods: methods.data };
  if (methods.isError) return { status: "failed", retry: methods.refetch };
  return { status: "loading" };
}

/** A list's change refused: its message key and values; null when it was made. */
export type ListFailure = { key: string; values?: Record<string, string | number> } | null;

/**
 * The lists dialog's changes to account groups, banks, holders and payment methods (ACV-150 to
 * ACV-180, ACV-490), each resolving to null when made, or to its message.
 */
export function useListWrites() {
  const create = useMutation({
    mutationFn: (args: { kind: ListKind; name: string }) =>
      ({
        account_groups: accountsGateway.createAccountGroup,
        banks: accountsGateway.createBank,
        holders: accountsGateway.createHolder,
        payment_methods: accountsGateway.createPaymentMethod,
      })[args.kind](args.name),
  });
  const rename = useMutation({
    mutationFn: (args: { kind: ListKind; id: string; name: string }) =>
      ({
        account_groups: accountsGateway.renameAccountGroup,
        banks: accountsGateway.renameBank,
        holders: accountsGateway.renameHolder,
        payment_methods: accountsGateway.renamePaymentMethod,
      })[args.kind](args.id, args.name),
  });
  const remove = useMutation({
    mutationFn: (args: { kind: ListKind; id: string }) =>
      ({
        account_groups: accountsGateway.deleteAccountGroup,
        banks: accountsGateway.deleteBank,
        holders: accountsGateway.deleteHolder,
        payment_methods: accountsGateway.deletePaymentMethod,
      })[args.kind](args.id),
  });
  const reorder = useMutation({
    mutationFn: (args: { id: string; position: number }) =>
      accountsGateway.reorderAccountGroup(args.id, args.position),
  });
  const failure = (error: unknown, kind: ListKind, name: string): ListFailure =>
    listFailure(error as AccountsError | TransactionsError, kind, name);
  return {
    /** Resolves to the new item's identity, or to its failure. */
    create: (
      kind: ListKind,
      name: string,
    ): Promise<{ made: true; id: string } | { made: false; failure: ListFailure }> =>
      create.mutateAsync({ kind, name }).then(
        (id) => ({ made: true as const, id }),
        (error) => ({ made: false as const, failure: failure(error, kind, name) }),
      ),
    rename: (kind: ListKind, id: string, name: string): Promise<ListFailure> =>
      rename.mutateAsync({ kind, id, name }).then(
        () => null,
        (error) => failure(error, kind, name),
      ),
    remove: (kind: ListKind, id: string, name: string): Promise<ListFailure> =>
      remove.mutateAsync({ kind, id }).then(
        () => null,
        (error) => failure(error, kind, name),
      ),
    reorder: (id: string, position: number): Promise<ListFailure> =>
      reorder.mutateAsync({ id, position }).then(
        () => null,
        () => ({ key: "common.changeFailed" }),
      ),
  };
}
