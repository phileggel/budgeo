import { useQuery } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId, AccountOverview } from "../../bindings";
import { queryKeys } from "../../infra/queries";
import { transactionsGateway } from "./gateway";
import { accountHeading, type TransactionRow, transactionRows } from "./presenter";

export type TransactionsState =
  | { status: "loading" }
  | { status: "failed" }
  | { status: "ready"; rows: TransactionRow[]; realBalance: number; bankBalance: number };

/**
 * An account's transactions in the view `transactions` (TRV-010), named from the payees, the
 * categories, the payment methods and the accounts, from the window's cache (ADR-002): the
 * core's changes mark those readings stale, and the view shows them again without the owner
 * asking (TRV-080).
 */
export function useTransactions(accountId: AccountId): {
  heading: { name: string; group: string; account: AccountOverview } | null;
  state: TransactionsState;
  reload: () => Promise<void>;
} {
  const { t } = useTranslation();
  const income = t("transactions.kindIncome");
  const expense = t("transactions.kindExpense");
  const transactions = useQuery({
    queryKey: queryKeys.transactions.account(accountId),
    queryFn: () => transactionsGateway.getAccountTransactions(accountId),
  });
  const payees = useQuery({
    queryKey: queryKeys.payees.all,
    queryFn: transactionsGateway.getPayees,
  });
  const nodes = useQuery({
    queryKey: queryKeys.categories.all,
    queryFn: transactionsGateway.getCategories,
  });
  const methods = useQuery({
    queryKey: queryKeys.transactions.paymentMethods,
    queryFn: transactionsGateway.getPaymentMethods,
  });
  const overview = useQuery({
    queryKey: queryKeys.accounts.overview,
    queryFn: transactionsGateway.getAccounts,
  });
  const readings = [transactions, payees, nodes, methods, overview];

  const reload = useCallback(async () => {
    await Promise.all([
      transactions.refetch(),
      payees.refetch(),
      nodes.refetch(),
      methods.refetch(),
      overview.refetch(),
    ]);
  }, [transactions.refetch, payees.refetch, nodes.refetch, methods.refetch, overview.refetch]);

  const rows = useMemo(
    () =>
      transactions.data && payees.data && nodes.data && methods.data && overview.data
        ? transactionRows(
            transactions.data.transactions,
            payees.data,
            nodes.data,
            methods.data,
            { income, expense },
            overview.data,
          )
        : null,
    [transactions.data, payees.data, nodes.data, methods.data, overview.data, income, expense],
  );

  let state: TransactionsState;
  if (rows && transactions.data && overview.data) {
    state = {
      status: "ready",
      rows,
      realBalance: transactions.data.real_balance,
      bankBalance: transactions.data.bank_balance,
    };
  } else if (readings.some((reading) => reading.isError)) {
    state = { status: "failed" };
  } else {
    state = { status: "loading" };
  }
  return { heading: accountHeading(overview.data, accountId), state, reload };
}
