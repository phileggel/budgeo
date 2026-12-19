import type { TransactionStatus } from "../../bindings";
import { shownCents } from "../../ui/amounts";
import { holds, readAmount } from "../../ui/text";
import type { TransactionRow } from "./presenter";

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
