import { canBeStale, queryKeys, staleKeys } from "./queries";

describe("the facts' map to the readings they make stale (ADR-002, #57)", () => {
  it("an accounts change that touches no account makes the accounts' readings stale", () => {
    expect(
      staleKeys({
        changes: [{ domain: "accounts", account_id: null, facts: ["bank_created"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.accounts.all]);
  });

  it("lost changes make everything stale", () => {
    expect(staleKeys({ changes: [], everything: true })).toBeNull();
  });

  it("no change makes nothing stale", () => {
    expect(staleKeys({ changes: [], everything: false })).toEqual([]);
  });
});

describe("the one listener of the core's changes (ADR-002, #57)", () => {
  it("never makes the first start stale", () => {
    expect(canBeStale(queryKeys.firstStart)).toBe(false);
    expect(canBeStale(queryKeys.accounts.overview)).toBe(true);
  });
});

describe("the categories' facts (#18)", () => {
  it("a categories change makes the categories' readings stale", () => {
    expect(
      staleKeys({
        changes: [{ domain: "categories", facts: ["category_created"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.categories.all]);
  });
});

describe("the payees' facts (#19)", () => {
  it("a payees change makes the payees' readings stale", () => {
    expect(
      staleKeys({
        changes: [{ domain: "payees", facts: ["payee_default_category_changed"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.payees.all]);
  });
});

describe("the facts carry the account they touch (ADR-002, #86)", () => {
  it("an accounts change to an account makes stale the accounts' readings and that account's transactions only", () => {
    expect(
      staleKeys({
        changes: [
          { domain: "accounts", account_id: "compte-tilleul", facts: ["opening_balance_changed"] },
        ],
        everything: false,
      }),
    ).toEqual([queryKeys.accounts.all, queryKeys.transactions.account("compte-tilleul")]);
  });

  it("a transactions change to an account makes stale its transactions, the balances and the payees' counts", () => {
    expect(
      staleKeys({
        changes: [
          {
            domain: "transactions",
            account_id: "compte-tilleul",
            facts: ["payment_method_created"],
          },
        ],
        everything: false,
      }),
    ).toEqual([
      queryKeys.transactions.account("compte-tilleul"),
      queryKeys.accounts.all,
      queryKeys.payees.all,
    ]);
  });

  it("a transactions change that touches no account makes every transactions reading and the payees' counts stale", () => {
    expect(
      staleKeys({
        changes: [{ domain: "transactions", account_id: null, facts: ["payment_method_created"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.transactions.all, queryKeys.payees.all]);
    // A merge whose payees could not be written moved transactions with no fact (TRX-070).
    expect(
      staleKeys({
        changes: [{ domain: "transactions", account_id: null, facts: [] }],
        everything: false,
      }),
    ).toEqual([queryKeys.transactions.all, queryKeys.payees.all]);
  });

  it("payees merged make every account's transactions stale, another payees change does not", () => {
    expect(
      staleKeys({
        changes: [{ domain: "payees", facts: ["payees_merged"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.payees.all, queryKeys.transactions.accounts]);
    expect(
      staleKeys({
        changes: [{ domain: "payees", facts: ["payee_renamed"] }],
        everything: false,
      }),
    ).toEqual([queryKeys.payees.all]);
  });

  it("one account's transactions key falls under every account's, which falls under all transactions", () => {
    const account = queryKeys.transactions.account("compte-tilleul");
    expect(account.slice(0, queryKeys.transactions.accounts.length)).toEqual([
      ...queryKeys.transactions.accounts,
    ]);
    expect(queryKeys.transactions.accounts.slice(0, 1)).toEqual([...queryKeys.transactions.all]);
    expect(queryKeys.transactions.paymentMethods.slice(0, 1)).toEqual([
      ...queryKeys.transactions.all,
    ]);
  });
});
