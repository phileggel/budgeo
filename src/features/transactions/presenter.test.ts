import type {
  AccountsOverview,
  AccountTransaction,
  CategoryNode,
  PayeeSummary,
  PaymentMethodSummary,
} from "../../bindings";
import { fromCents, shownCents } from "../../ui/amounts";
import {
  accountHeading,
  categoryLabel,
  dateFormatter,
  type Filters,
  nextSort,
  readFilters,
  START_FILTERS,
  START_SORT,
  shownRows,
  statusLabel,
  type TransactionRow,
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
          amount: 2_500_000,
          running_balance: 11_500_000,
        }),
      ],
      payees,
      nodes,
      methods,
      { income: "Revenus", expense: "Dépenses" },
    );
    expect(rows).toEqual([
      {
        id: "t1",
        order: 0,
        date: "2026-11-02",
        payee: "Marché couvert",
        category: "Logement › Énergie",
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
        lines: [],
        categoryPaths: [],
        paymentMethod: "",
        amount: 2_500_000,
        status: "reconciled",
        balance: 11_500_000,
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
      { column: "amount", descending: false },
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
    expect(nextSort(START_SORT, "amount")).toEqual({ column: "amount", descending: false });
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

  it("TRV-190: by amount, its sign counted; by status, entered, cleared, reconciled", () => {
    expect(shown({}, { column: "amount", descending: false })).toEqual([
      "t2",
      "t4",
      "t1",
      "t3",
      "t0",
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
