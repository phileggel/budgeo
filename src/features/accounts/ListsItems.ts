import type { AccountLists } from "../../bindings";
import { byName } from "../../ui/lists";
import type { ListKind } from "./presenter";
import type { PaymentMethodsState } from "./useAccounts";

/** An item of a tab, with the number of accounts, or of transactions, that use it. */
export type Item = { id: string; name: string; count: number };

/** A name typed in place: a new item's (`id` null) or an item's new name. */
export type Typing = { id: string | null; text: string };

export const TABS: { kind: ListKind; label: string; empty: string; add: string }[] = [
  {
    kind: "account_groups",
    label: "accounts.tabGroups",
    empty: "accounts.emptyGroups",
    add: "accounts.addGroup",
  },
  {
    kind: "banks",
    label: "accounts.tabBanks",
    empty: "accounts.emptyBanks",
    add: "accounts.addBank",
  },
  {
    kind: "holders",
    label: "accounts.tabHolders",
    empty: "accounts.emptyHolders",
    add: "accounts.addHolder",
  },
  {
    kind: "payment_methods",
    label: "accounts.tabPaymentMethods",
    empty: "accounts.emptyPaymentMethods",
    add: "accounts.addPaymentMethod",
  },
];

/**
 * A tab's items: the account groups in their positions; the banks, holders and payment methods
 * by name (UXC-140, ACV-550).
 */
export function itemsOf(
  kind: ListKind,
  lists: AccountLists,
  paymentMethods: PaymentMethodsState,
  language: string,
): Item[] {
  switch (kind) {
    case "account_groups":
      return lists.account_groups.map((g) => ({
        id: g.account_group_id,
        name: g.name,
        count: g.account_count,
      }));
    case "banks":
      return byName(
        lists.banks.map((b) => ({ id: b.bank_id, name: b.name, count: b.account_count })),
        language,
      );
    case "holders":
      return byName(
        lists.holders.map((h) => ({ id: h.holder_id, name: h.name, count: h.account_count })),
        language,
      );
    case "payment_methods":
      return paymentMethods.status === "ready"
        ? byName(
            paymentMethods.methods.map((m) => ({
              id: m.payment_method_id,
              name: m.name,
              count: m.transaction_count,
            })),
            language,
          )
        : [];
  }
}

/** The words that count what uses an item: accounts, or transactions for a payment method. */
export function countKey(kind: ListKind): string {
  return kind === "payment_methods" ? "accounts.transactionCount" : "accounts.accountCount";
}
