import type {
  AccountId,
  AccountsOverview,
  AccountTransaction,
  CategoryId,
  CategoryNode,
  PayeeSummary,
  PaymentMethodSummary,
  TransactionStatus,
} from "../../bindings";

/** A transaction as its row shows it (TRV-010): names in place of identities. */
export type TransactionRow = {
  id: string;
  /** `YYYY-MM-DD`, formatted when the row is drawn. */
  date: string;
  payee: string;
  category: string;
  paymentMethod: string;
  amount: number;
  status: TransactionStatus;
  balance: number;
};

/**
 * A category as a transaction shows it: its last two levels ("Alimentation › Courses"), or its
 * name alone at the top of its kind; nothing for none or one not read yet.
 */
export function categoryLabel(id: CategoryId | null, byId: Map<CategoryId, CategoryNode>): string {
  const node = id === null ? undefined : byId.get(id);
  if (!node) return "";
  const group = node.category_group_id === null ? undefined : byId.get(node.category_group_id);
  return group ? `${group.name} › ${node.name}` : node.name;
}

/** The translation key of a transaction status's label; none for a transaction entered. */
export function statusLabel(status: TransactionStatus): string | null {
  switch (status) {
    case "entered":
      return null;
    case "cleared":
      return "transactions.cleared";
    case "reconciled":
      return "transactions.reconciled";
  }
}

/** Formats a `YYYY-MM-DD` date in the interface's language, day, month and year in figures. */
export function dateFormatter(language: string): (date: string) => string {
  const format = new Intl.DateTimeFormat(language, {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    timeZone: "UTC",
  });
  return (date) => {
    const [year, month, day] = date.split("-").map(Number);
    return format.format(new Date(Date.UTC(year, month - 1, day)));
  };
}

/** The account's transactions as their rows show them, in transaction order (TRX-040). */
export function transactionRows(
  transactions: AccountTransaction[],
  payees: PayeeSummary[],
  nodes: CategoryNode[],
  methods: PaymentMethodSummary[],
): TransactionRow[] {
  const payeeNames = new Map(payees.map((payee) => [payee.payee_id, payee.name]));
  const byId = new Map(nodes.map((node) => [node.category_id, node]));
  const methodNames = new Map(methods.map((method) => [method.payment_method_id, method.name]));
  const categories = new Map<CategoryId, string>();
  return transactions.map((transaction) => {
    const categoryId = transaction.category_id;
    let category = "";
    if (categoryId !== null) {
      category = categories.get(categoryId) ?? categoryLabel(categoryId, byId);
      categories.set(categoryId, category);
    }
    return {
      id: transaction.transaction_id,
      date: transaction.transaction_date,
      payee: (transaction.payee_id && payeeNames.get(transaction.payee_id)) || "",
      category,
      paymentMethod:
        (transaction.payment_method_id && methodNames.get(transaction.payment_method_id)) || "",
      amount: transaction.amount,
      status: transaction.transaction_status,
      balance: transaction.running_balance,
    };
  });
}

/** The account's name and its account group's, for the view's heading; none until read. */
export function accountHeading(
  overview: AccountsOverview | undefined,
  accountId: AccountId,
): { name: string; group: string } | null {
  for (const group of overview?.account_groups ?? []) {
    const account = group.accounts.find((a) => a.account_id === accountId);
    if (account) return { name: account.name, group: group.name };
  }
  return null;
}
