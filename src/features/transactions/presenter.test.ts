import type {
  AccountsOverview,
  AccountTransaction,
  CategoryNode,
  PayeeSummary,
  PaymentMethodSummary,
} from "../../bindings";
import {
  accountHeading,
  categoryLabel,
  dateFormatter,
  statusLabel,
  transactionRows,
} from "./presenter";

// Invented data only.
function node(id: string, name: string, group: string | null, level: number): CategoryNode {
  return {
    category_id: id,
    name,
    kind: "expense",
    category_group_id: group,
    position: 1,
    level,
    category_count: 0,
  };
}

const nodes: CategoryNode[] = [
  node("c1", "Maison", null, 1),
  node("c2", "Logement", "c1", 2),
  node("c3", "Énergie", "c2", 3),
  node("c4", "Santé", null, 1),
];
const byId = new Map(nodes.map((n) => [n.category_id, n]));

function transaction(id: string, extra: Partial<AccountTransaction> = {}): AccountTransaction {
  return {
    transaction_id: id,
    transaction_date: "2026-11-02",
    value_date: null,
    payee_id: null,
    category_id: null,
    payment_method_id: null,
    amount: -1_000,
    transaction_status: "entered",
    cheque_number: null,
    note: null,
    running_balance: 9_000,
    ...extra,
  };
}

describe("transactions presenter (TRV-010)", () => {
  it("TRV-010: a category shows its last two levels; a top category, its name alone", () => {
    expect(categoryLabel("c3", byId)).toBe("Logement › Énergie");
    expect(categoryLabel("c2", byId)).toBe("Maison › Logement");
    expect(categoryLabel("c4", byId)).toBe("Santé");
    expect(categoryLabel(null, byId)).toBe("");
    expect(categoryLabel("inconnue", byId)).toBe("");
  });

  it("TRV-010: a transaction status shows as a label, none when entered", () => {
    expect(statusLabel("entered")).toBeNull();
    expect(statusLabel("cleared")).toBe("transactions.cleared");
    expect(statusLabel("reconciled")).toBe("transactions.reconciled");
  });

  it("TRV-010: a date shows in the interface's language", () => {
    expect(dateFormatter("fr")("2026-11-02")).toBe("02/11/2026");
    expect(dateFormatter("en-GB")("2026-11-28")).toBe("28/11/2026");
  });

  it("TRV-010: each transaction is named from the payees, categories and payment methods", () => {
    const payees: PayeeSummary[] = [
      {
        payee_id: "p1",
        name: "Marché couvert",
        default_category_id: null,
        note: null,
        transaction_count: 1,
      },
    ];
    const methods: PaymentMethodSummary[] = [
      { payment_method_id: "m1", name: "Carte", transaction_count: 1 },
    ];
    const rows = transactionRows(
      [
        transaction("t1", { payee_id: "p1", category_id: "c3", payment_method_id: "m1" }),
        transaction("t2", {
          transaction_status: "reconciled",
          amount: 2_500,
          running_balance: 11_500,
        }),
      ],
      payees,
      nodes,
      methods,
    );
    expect(rows).toEqual([
      {
        id: "t1",
        date: "2026-11-02",
        payee: "Marché couvert",
        category: "Logement › Énergie",
        paymentMethod: "Carte",
        amount: -1_000,
        status: "entered",
        balance: 9_000,
      },
      {
        id: "t2",
        date: "2026-11-02",
        payee: "",
        category: "",
        paymentMethod: "",
        amount: 2_500,
        status: "reconciled",
        balance: 11_500,
      },
    ]);
  });

  it("TRV-010: the heading names the account and its account group", () => {
    const overview: AccountsOverview = {
      account_groups: [
        {
          account_group_id: "g1",
          name: "Courant",
          position: 1,
          account_group_total: { real_balance: 0, bank_balance: 0 },
          accounts: [
            {
              account_id: "a1",
              name: "Compte courant",
              account_group_id: "g1",
              position: 1,
              account_type: "current",
              bank_id: null,
              holder_ids: [],
              account_number: null,
              note: null,
              opening_date: "2026-11-01",
              opening_balance: 0,
              overdraft_limit: null,
              left_out_of_totals: false,
              account_state: "open",
              real_balance: 0,
              bank_balance: 0,
            },
          ],
        },
      ],
      overall_total: { real_balance: 0, bank_balance: 0 },
    };
    expect(accountHeading(overview, "a1")).toEqual({ name: "Compte courant", group: "Courant" });
    expect(accountHeading(overview, "a9")).toBeNull();
    expect(accountHeading(undefined, "a1")).toBeNull();
  });
});
