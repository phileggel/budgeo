import type {
  AccountsOverview,
  AccountTransaction,
  CategoryNode,
  PayeeSummary,
  PaymentMethodSummary,
} from "../../bindings";
import { fromCents, shownCents } from "../../ui/amounts";
import { type Filters, readFilters, START_FILTERS } from "./filters";
import {
  accountHeading,
  amountColumn,
  categoryLabel,
  nextSort,
  START_SORT,
  shownRows,
  statusLabel,
  type TransactionRow,
  transactionRows,
} from "./presenter";

// Invented data only.
function node(id: string, name: string, group: string | null, path: string[]): CategoryNode {
  return {
    category_id: id,
    name,
    kind: "expense",
    category_group_id: group,
    position: 1,
    level: path.length,
    category_count: 0,
    path,
  };
}

const nodes: CategoryNode[] = [
  node("c1", "Maison", null, ["Maison"]),
  node("c2", "Logement", "c1", ["Maison", "Logement"]),
  node("c3", "Énergie", "c2", ["Maison", "Logement", "Énergie"]),
  node("c4", "Santé", null, ["Santé"]),
];
const byId = new Map(nodes.map((n) => [n.category_id, n]));

/** A transaction; with `category_id`, one line of its amount under it, unless `lines` are given. */
function transaction(
  id: string,
  {
    category_id = null,
    ...extra
  }: Partial<AccountTransaction> & { category_id?: string | null } = {},
): AccountTransaction {
  return {
    transaction_id: id,
    transaction_date: "2026-11-02",
    value_date: null,
    payee_id: null,
    lines: [{ category_id, amount: extra.amount ?? -1_000_000 }],
    payment_method_id: null,
    amount: -1_000_000,
    transaction_status: "entered",
    cheque_number: null,
    note: null,
    running_balance: 9_000_000,
    transfer: null,
    ...extra,
  };
}

/** The accounts the transfers name: Courant and Livret, in one account group. */
function overviewOf(names: Record<string, string>): AccountsOverview {
  return {
    account_groups: [
      {
        account_group_id: "g1",
        name: "Banques",
        position: 1,
        account_group_total: { real_balance: 0, bank_balance: 0 },
        accounts: Object.entries(names).map(([account_id, name], at) => ({
          account_id,
          name,
          account_group_id: "g1",
          position: at + 1,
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
        })),
      },
    ],
    overall_total: { real_balance: 0, bank_balance: 0 },
  };
}
const accounts = overviewOf({ a1: "Courant", a2: "Livret" });

describe("transactions presenter (TRV-010)", () => {
  it("TRV-010: a category shows its last two levels; a top category, its name alone", () => {
    expect(categoryLabel("c3", byId)).toBe("Logement › Énergie");
    expect(categoryLabel("c2", byId)).toBe("Maison › Logement");
    expect(categoryLabel("c4", byId)).toBe("Santé");
    expect(categoryLabel(null, byId)).toBe("");
    expect(categoryLabel("inconnue", byId)).toBe("");
  });

  it("TRV-010: a transaction status shows as a label, entered included", () => {
    expect(statusLabel("entered")).toBe("transactions.entered");
    expect(statusLabel("cleared")).toBe("transactions.cleared");
    expect(statusLabel("reconciled")).toBe("transactions.reconciled");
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
          amount: 2_500_000,
          running_balance: 11_500_000,
        }),
      ],
      payees,
      nodes,
      methods,
      { income: "Revenus", expense: "Dépenses" },
      accounts,
    );
    expect(rows).toEqual([
      {
        id: "t1",
        order: 0,
        date: "2026-11-02",
        payee: "Marché couvert",
        category: "Logement › Énergie",
        transfer: null,
        lines: [],
        categoryPaths: ["Dépenses › Maison › Logement › Énergie"],
        paymentMethod: "Carte",
        amount: -1_000_000,
        status: "entered",
        balance: 9_000_000,
      },
      {
        id: "t2",
        order: 1,
        date: "2026-11-02",
        payee: "",
        category: "",
        transfer: null,
        lines: [],
        categoryPaths: [],
        paymentMethod: "",
        amount: 2_500_000,
        status: "reconciled",
        balance: 11_500_000,
      },
    ]);
  });

  it("TRV-270-E1, TRV-270-E2: a transfer names the account on its other side, in place of its category", () => {
    const rows = transactionRows(
      [
        transaction("t1", {
          amount: -50_000_000,
          transfer: { side: "outgoing", other_account_id: "a2" },
        }),
        transaction("t2", {
          amount: 50_000_000,
          transfer: { side: "incoming", other_account_id: "a1" },
        }),
      ],
      [],
      nodes,
      [],
      { income: "Revenus", expense: "Dépenses" },
      accounts,
    );
    expect(rows.map((r) => [r.category, r.transfer])).toEqual([
      ["", { side: "outgoing", account: "Livret" }],
      ["", { side: "incoming", account: "Courant" }],
    ]);
  });

  it("TRV-080-E1: a renamed account renames the transfer that shows it", () => {
    const outgoing = transaction("t1", {
      amount: -50_000_000,
      transfer: { side: "outgoing", other_account_id: "a2" },
    });
    const kinds = { income: "Revenus", expense: "Dépenses" };
    const renamed = overviewOf({ a1: "Courant", a2: "Épargne" });
    expect(transactionRows([outgoing], [], nodes, [], kinds, renamed)[0].transfer).toEqual({
      side: "outgoing",
      account: "Épargne",
    });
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
    expect(accountHeading(overview, "a1")).toMatchObject({
      name: "Compte courant",
      group: "Courant",
    });
    expect(accountHeading(overview, "a9")).toBeNull();
    expect(accountHeading(undefined, "a1")).toBeNull();
  });
});

// Invented data only, in transaction order (TRX-040); each amount given in cents.
function row(
  order: number,
  date: string,
  payee: string,
  path: string,
  paymentMethod: string,
  amount: number,
  status: TransactionRow["status"],
): TransactionRow {
  const levels = path.split(" › ").slice(1);
  return {
    id: `t${order}`,
    order,
    date,
    payee,
    category: levels.slice(-2).join(" › "),
    transfer: null,
    lines: [],
    categoryPaths: path === "" ? [] : [path],
    paymentMethod,
    amount: fromCents(amount),
    status,
    balance: 0,
  };
}

const rows: TransactionRow[] = [
  row(0, "2026-11-02", "Employeur Durand", "Revenus › Salaires", "Virement", 254_000, "reconciled"),
  row(
    1,
    "2026-11-05",
    "Marché couvert",
    "Dépenses › Alimentation › Courses",
    "Carte",
    -6_245,
    "reconciled",
  ),
  row(2, "2026-11-12", "", "", "Chèque", -31_450, "cleared"),
  row(
    3,
    "2026-11-28",
    "Marché couvert",
    "Dépenses › Alimentation › Courses",
    "Carte",
    -4_870,
    "entered",
  ),
  row(
    4,
    "2026-11-28",
    "Électricité du Sud",
    "Dépenses › Logement › Énergie",
    "Prélèvement",
    -9_120,
    "cleared",
  ),
];

/** Whether a filter is set (TRV-160). */
const isSet = (filters: Filters) => readFilters(filters).set;

function shown(filters: Partial<Filters>, sort = START_SORT): string[] {
  return shownRows(rows, { ...START_FILTERS, ...filters }, sort, "fr").map((r) => r.id);
}

describe("filters and sorts (TRV-140 to TRV-190)", () => {
  it("TRV-140, TRV-150: no filter and the transaction order at the start", () => {
    expect(shown({})).toEqual(["t0", "t1", "t2", "t3", "t4"]);
    expect(isSet(START_FILTERS)).toBe(false);
  });

  it("TRV-160: dates admit the transactions between them, both included", () => {
    expect(shown({ from: "2026-11-05", to: "2026-11-28" })).toEqual(["t1", "t2", "t3", "t4"]);
    expect(shown({ to: "2026-11-05" })).toEqual(["t0", "t1"]);
    expect(shown({ from: "2026-11-28", to: "2026-11-05" })).toEqual([]);
  });

  it("TRV-160: payee and category hold the text typed, capitals and accents aside", () => {
    expect(shown({ payee: "MARCHE" })).toEqual(["t1", "t3"]);
    expect(shown({ payee: " " })).toEqual(["t0", "t1", "t3", "t4"]);
    // The category's path, its kind first (PYV-270); none is hidden while the filter holds text.
    expect(shown({ category: "dépenses" })).toEqual(["t1", "t3", "t4"]);
    expect(shown({ category: "aliment" })).toEqual(["t1", "t3"]);
  });

  it("TRV-160-E2, UXC-335: an amount is filtered by its size as shown, rounded to the cent", () => {
    const held = { ...rows[1], id: "held", amount: -1_524_490 };
    const half = { ...rows[1], id: "half", amount: 1_524_500 };
    const admitted = (min: string, max: string) =>
      [held, half].filter(readFilters({ ...START_FILTERS, min, max }).admits).map((r) => r.id);
    expect(admitted("15.24", "15.24")).toEqual(["held"]);
    expect(admitted("15.25", "15.25")).toEqual(["half"]);
  });

  it("TRV-190: amounts sort as they are held, not as they are shown", () => {
    const smaller = { ...rows[1], id: "smaller", amount: 1_524_490 };
    const larger = { ...rows[1], id: "larger", amount: 1_524_499 };
    expect(shownCents(smaller.amount)).toBe(shownCents(larger.amount));
    const sorted = shownRows(
      [larger, smaller],
      START_FILTERS,
      { column: "credit", descending: false },
      "fr",
    );
    expect(sorted.map((r) => r.id)).toEqual(["smaller", "larger"]);
  });

  it("TRV-160: amounts compare sizes, signs ignored, both included", () => {
    expect(shown({ min: "62,45", max: "91.20" })).toEqual(["t1", "t4"]);
    expect(shown({ min: "-62,45", max: "-91.20" })).toEqual(["t1", "t4"]);
    expect(shown({ min: "300" })).toEqual(["t0", "t2"]);
    expect(shown({ min: "100", max: "50" })).toEqual([]);
  });

  it("TRV-160: statuses admit the transactions whose status is ticked", () => {
    expect(shown({ statuses: { entered: true, cleared: false, reconciled: false } })).toEqual([
      "t3",
    ]);
    expect(
      isSet({ ...START_FILTERS, statuses: { ...START_FILTERS.statuses, cleared: false } }),
    ).toBe(true);
  });

  it("TRV-160, UXC-310 to UXC-330: a date or an amount that cannot be read says so and sets no filter", () => {
    const filters = { ...START_FILTERS, from: "?", min: "douze", max: "1,234" };
    expect(readFilters(filters).problems).toEqual({
      from: "common.dateUnreadable",
      min: "common.amountUnreadable",
      max: "common.amountFraction",
    });
    expect(isSet(filters)).toBe(false);
    expect(shown(filters)).toEqual(["t0", "t1", "t2", "t3", "t4"]);
  });

  it("TRV-130: a column sorts ascending, then descending; another column starts ascending", () => {
    expect(nextSort(START_SORT, "date")).toEqual({ column: "date", descending: true });
    expect(nextSort({ column: "date", descending: true }, "date")).toEqual(START_SORT);
    expect(nextSort(START_SORT, "debit")).toEqual({ column: "debit", descending: false });
  });

  it("TRV-190: by date descending, the whole transaction order reversed", () => {
    expect(shown({}, { column: "date", descending: true })).toEqual(["t4", "t3", "t2", "t1", "t0"]);
  });

  it("TRV-190: by payee, alphabetically, the empty last; equal rows keep their transaction order", () => {
    expect(shown({}, { column: "payee", descending: false })).toEqual([
      "t4",
      "t0",
      "t1",
      "t3",
      "t2",
    ]);
    expect(shown({}, { column: "payee", descending: true })).toEqual([
      "t1",
      "t3",
      "t0",
      "t4",
      "t2",
    ]);
  });

  it("TRV-190: by category, the text the row shows", () => {
    expect(shown({}, { column: "category", descending: false })).toEqual([
      "t1",
      "t3",
      "t4",
      "t0",
      "t2",
    ]);
  });

  it("TRV-190: by Debit or Credit, the size as held, the other column's last; by status, entered, cleared, reconciled", () => {
    expect(shown({}, { column: "debit", descending: false })).toEqual([
      "t3",
      "t1",
      "t4",
      "t2",
      "t0",
    ]);
    expect(shown({}, { column: "debit", descending: true })).toEqual([
      "t2",
      "t4",
      "t1",
      "t3",
      "t0",
    ]);
    expect(shown({}, { column: "credit", descending: true })).toEqual([
      "t0",
      "t1",
      "t2",
      "t3",
      "t4",
    ]);
    expect(shown({}, { column: "status", descending: false })).toEqual([
      "t3",
      "t2",
      "t4",
      "t0",
      "t1",
    ]);
    expect(shown({}, { column: "payment_method", descending: true })).toEqual([
      "t0",
      "t4",
      "t2",
      "t1",
      "t3",
    ]);
  });
});

describe("transfers in the filters and the sort (TRV-160, TRV-190)", () => {
  const transfer: TransactionRow = {
    ...row(5, "2026-11-30", "", "", "Virement", -50_000, "entered"),
    transfer: { side: "outgoing", account: "Livret" },
  };
  const withTransfer = [...rows, transfer];

  it("TRV-160-E6: typing Transfer in the category filter shows no transfer", () => {
    const filters = { ...START_FILTERS, category: "Virement" };
    expect(shownRows(withTransfer, filters, START_SORT, "fr").map((r) => r.id)).toEqual([]);
  });

  it("TRV-190-E4: by category, a transfer comes last with the uncategorised", () => {
    const sort = { column: "category", descending: false } as const;
    expect(shownRows(withTransfer, START_FILTERS, sort, "fr").map((r) => r.id)).toEqual([
      "t1",
      "t3",
      "t4",
      "t0",
      "t2",
      "t5",
    ]);
  });
});

describe("the Debit and Credit columns (TRV-190, TRV-280)", () => {
  // Payments of −980.00 € and −18.45 €, a salary of +2,850.00 €; invented.
  const three = [
    row(0, "2026-03-02", "Propriétaire", "", "", -98_000, "entered"),
    row(1, "2026-03-03", "Pharmacie", "", "", -1_845, "entered"),
    row(2, "2026-03-04", "Employeur", "", "", 285_000, "entered"),
  ];
  const sorted = (descending: boolean) =>
    shownRows(three, START_FILTERS, { column: "debit", descending }, "fr").map((r) => r.payee);

  it("TRV-190-E2: Alt+5 sorts the Debit column by size, the salary last", () => {
    expect(sorted(false)).toEqual(["Pharmacie", "Propriétaire", "Employeur"]);
  });

  it("TRV-190-E3: Alt+5 twice reverses it, the salary still last", () => {
    expect(sorted(true)).toEqual(["Propriétaire", "Pharmacie", "Employeur"]);
  });

  it("TRV-280-E1, E2, E4: a negative or zero amount is a debit, a positive one a credit, as rounded", () => {
    expect(amountColumn(fromCents(-1_845))).toBe("debit");
    expect(amountColumn(fromCents(285_000))).toBe("credit");
    expect(amountColumn(-400)).toBe("debit");
    expect(amountColumn(400)).toBe("debit");
    expect(amountColumn(0)).toBe("debit");
  });

  it("TRV-160-E2, E4, E5: the amount filter reads the shown size, whatever the sign typed", () => {
    const payment = { ...rows[1], id: "payment", amount: fromCents(-1_845) };
    const refund = { ...rows[1], id: "refund", amount: fromCents(1_845) };
    const odd = { ...rows[1], id: "odd", amount: -1_524_490 };
    const admitted = (min: string, max: string) =>
      shownRows([payment, refund, odd], { ...START_FILTERS, min, max }, START_SORT, "fr").map(
        (r) => r.id,
      );
    expect(admitted("18,45", "18,45")).toEqual(["payment", "refund"]);
    expect(admitted("-18,45", "-18,45")).toEqual(["payment", "refund"]);
    expect(admitted("15.24", "15.24")).toEqual(["odd"]);
  });
});
