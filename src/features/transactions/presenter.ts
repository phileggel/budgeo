import type {
  AccountId,
  AccountsOverview,
  AccountTransaction,
  CategoryId,
  CategoryKind,
  CategoryNode,
  PayeeSummary,
  PaymentMethodSummary,
  TransactionStatus,
  TransferSide,
} from "../../bindings";
import { shownCents } from "../../ui/amounts";
import { categoryChoices } from "../shared/categories";
import { holds, readAmount } from "../shared/text";

/** A transaction line of a split transaction, as the list shows it under it (TRV-250). */
export type SplitLine = {
  category: string;
  amount: number;
};

/** The transfer a transaction is in, as its row shows it (TRV-270): its side, and the name of
 * the account of the transfer's other transaction. */
export type TransferLabel = {
  side: TransferSide;
  account: string;
};

/** A transaction as its row shows it (TRV-010): names in place of identities. */
export type TransactionRow = {
  id: string;
  /** Its place in the transaction order (TRX-040), from 0. */
  order: number;
  /** `YYYY-MM-DD`, formatted when the row is drawn. */
  date: string;
  payee: string;
  /**
   * Its one transaction line's category (TRV-245); none for a split transaction or a transfer,
   * which has no category (TRX-270).
   */
  category: string;
  /** The transfer it is in, shown in place of its category (TRV-270); none for a plain one. */
  transfer?: TransferLabel | null;
  /** Its transaction lines when it has several (TRV-240, TRV-250); none when it has one. */
  lines: SplitLine[];
  /**
   * The paths of the categories its lines are filed under, each its kind first, as the
   * category filter reads them (TRV-160, PYV-270, TRX-250).
   */
  categoryPaths: string[];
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
  const group = node.category_group_id == null ? undefined : byId.get(node.category_group_id);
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

/**
 * The account's transactions as their rows show them, in transaction order (TRX-040), the
 * accounts on their transfers' other side named from `overview` (TRV-270).
 */
export function transactionRows(
  transactions: AccountTransaction[],
  payees: PayeeSummary[],
  nodes: CategoryNode[],
  methods: PaymentMethodSummary[],
  kinds: Record<CategoryKind, string>,
  overview: AccountsOverview,
): TransactionRow[] {
  const accountNames = new Map(
    overview.account_groups.flatMap((group) =>
      group.accounts.map((account) => [account.account_id, account.name] as const),
    ),
  );
  const payeeNames = new Map(payees.map((payee) => [payee.payee_id, payee.name]));
  const byId = new Map(nodes.map((node) => [node.category_id, node]));
  const paths = new Map(categoryChoices(nodes, kinds).map((choice) => [choice.id, choice.path]));
  const methodNames = new Map(methods.map((method) => [method.payment_method_id, method.name]));
  const categories = new Map<CategoryId, string>();
  const label = (id: CategoryId | null) => {
    if (id === null) return "";
    const known = categories.get(id);
    if (known !== undefined) return known;
    const found = categoryLabel(id, byId);
    categories.set(id, found);
    return found;
  };
  return transactions.map((transaction, order) => {
    const split = transaction.lines.length > 1;
    const categoryPaths = transaction.lines.flatMap(({ category_id }) => {
      const path = category_id == null ? undefined : paths.get(category_id);
      return path ? [path] : [];
    });
    return {
      id: transaction.transaction_id,
      order,
      date: transaction.transaction_date,
      payee: (transaction.payee_id && payeeNames.get(transaction.payee_id)) || "",
      category: split ? "" : label(transaction.lines[0]?.category_id ?? null),
      transfer: transaction.transfer && {
        side: transaction.transfer.side,
        account: accountNames.get(transaction.transfer.other_account_id) ?? "",
      },
      lines: split
        ? transaction.lines.map((line) => ({
            category: label(line.category_id ?? null),
            amount: line.amount,
          }))
        : [],
      categoryPaths,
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

/**
 * What the filter bar holds (TRV-160), as typed: dates as `YYYY-MM-DD`, empty when none, or any
 * other text when the date field cannot read what is typed; amounts as typed; the statuses
 * ticked. They only narrow what the view shows: nothing reaches the core.
 */
export type Filters = {
  from: string;
  to: string;
  payee: string;
  category: string;
  min: string;
  max: string;
  statuses: Record<TransactionStatus, boolean>;
};

/** TRV-140: no date, payee, category or amount; every transaction status ticked. */
export const START_FILTERS: Filters = {
  from: "",
  to: "",
  payee: "",
  category: "",
  min: "",
  max: "",
  statuses: { entered: true, cleared: true, reconciled: true },
};

/** The fields of the bar that read a date or an amount, and may not read it (TRV-160). */
export type ReadField = "from" | "to" | "min" | "max";

/**
 * The filters as read (TRV-160): whether a transaction is shown, and the message key of each
 * date or amount that cannot be read (UXC-310 to UXC-330), whose filter is then not set.
 */
export function readFilters(filters: Filters): {
  admits: (row: TransactionRow) => boolean;
  problems: Partial<Record<ReadField, string>>;
  set: boolean;
} {
  const problems: Partial<Record<ReadField, string>> = {};
  const date = (field: "from" | "to"): string | null => {
    const text = filters[field];
    if (text === "") return null;
    if (/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
    problems[field] = "common.dateUnreadable";
    return null;
  };
  const size = (field: "min" | "max"): number | null => {
    const text = filters[field];
    if (text.trim() === "") return null;
    const read = readAmount(text);
    if ("amount" in read) return Math.abs(shownCents(read.amount));
    problems[field] =
      read.problem === "fraction" ? "common.amountFraction" : "common.amountUnreadable";
    return null;
  };
  const from = date("from");
  const to = date("to");
  const min = size("min");
  const max = size("max");
  const { payee, category, statuses } = filters;
  const set =
    from !== null ||
    to !== null ||
    min !== null ||
    max !== null ||
    payee !== "" ||
    category !== "" ||
    !statuses.entered ||
    !statuses.cleared ||
    !statuses.reconciled;
  const admits = (row: TransactionRow) =>
    (from === null || row.date >= from) &&
    (to === null || row.date <= to) &&
    (payee === "" || (row.payee !== "" && holds(row.payee, payee))) &&
    (category === "" || row.categoryPaths.some((path) => holds(path, category))) &&
    (min === null || Math.abs(shownCents(row.amount)) >= min) &&
    (max === null || Math.abs(shownCents(row.amount)) <= max) &&
    statuses[row.status];
  return { admits, problems, set };
}

/** The columns that sort, in the order of Alt+1 to Alt+7 (TRV-190); the balance does not. */
export const SORT_COLUMNS = [
  "date",
  "payee",
  "category",
  "payment_method",
  "debit",
  "credit",
  "status",
] as const;
export type SortColumn = (typeof SORT_COLUMNS)[number];
export type Sort = { column: SortColumn; descending: boolean };

/** TRV-150: by date, ascending, the transaction order. */
export const START_SORT: Sort = { column: "date", descending: false };

/** TRV-130: sorted by `column`, ascending, or descending when it is already ascending by it. */
export function nextSort(sort: Sort, column: SortColumn): Sort {
  return { column, descending: sort.column === column && !sort.descending };
}

const STATUS_ORDER: Record<TransactionStatus, number> = { entered: 0, cleared: 1, reconciled: 2 };

/**
 * TRV-280: the column an amount is shown in: Credit when its value rounded to the cent is
 * positive (UXC-335), Debit when it is negative or zero.
 */
export function amountColumn(amount: number): "debit" | "credit" {
  return shownCents(amount) > 0 ? "credit" : "debit";
}

/** TRV-290: a list narrower than this, in pixels, leaves the payment method out. */
export const NARROW_WIDTH = 900;

/**
 * The rows the filters admit, in the order of the sort (TRV-160, TRV-190), for the time the view
 * shows them: it changes nothing in the core. By date, the transaction order, reversed whole
 * when descending; by a text, alphabetically, the empty ones last in both directions, a split
 * transaction or a transfer counting as an empty one by category; by the Debit or the Credit
 * column, by the size of the amount as held, one in the other column counting as an empty one;
 * equal rows keep their transaction order, earliest first, in both directions. A split
 * transaction's lines stay with it (TRV-250).
 */
export function shownRows(
  rows: TransactionRow[],
  filters: Filters,
  sort: Sort,
  language: string,
): TransactionRow[] {
  const { admits } = readFilters(filters);
  const shown = rows.filter(admits);
  const { column, descending } = sort;
  if (column === "date") return descending ? shown.reverse() : shown;
  const direction = descending ? -1 : 1;
  const byOrder = (a: TransactionRow, b: TransactionRow) => a.order - b.order;
  if (column === "status") {
    const key = (r: TransactionRow) => STATUS_ORDER[r.status];
    return shown.sort((a, b) => direction * (key(a) - key(b)) || byOrder(a, b));
  }
  if (column === "debit" || column === "credit") {
    // By the size of the amount as held (ACC-010); one in the other column counts as empty.
    const held = (r: TransactionRow) => amountColumn(r.amount) === column;
    return shown.sort((a, b) => {
      if (!held(a) || !held(b)) return (held(a) ? 0 : 1) - (held(b) ? 0 : 1) || byOrder(a, b);
      return direction * (Math.abs(a.amount) - Math.abs(b.amount)) || byOrder(a, b);
    });
  }
  const text = {
    payee: (r: TransactionRow) => r.payee,
    category: (r: TransactionRow) => r.category,
    payment_method: (r: TransactionRow) => r.paymentMethod,
  }[column];
  const collator = new Intl.Collator(language);
  return shown.sort((a, b) => {
    const [x, y] = [text(a), text(b)];
    if (x === "" || y === "") return (x === "" ? 1 : 0) - (y === "" ? 1 : 0) || byOrder(a, b);
    return direction * collator.compare(x, y) || byOrder(a, b);
  });
}
