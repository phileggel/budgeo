import { canBeStale, queryKeys, staleKeys } from "./queries";

describe("the facts' map to the readings they make stale (ADR-002, #57)", () => {
  it("an accounts change makes the accounts' readings stale", () => {
    expect(
      staleKeys({
        changes: [{ domain: "accounts", facts: ["account_created"] }],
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
