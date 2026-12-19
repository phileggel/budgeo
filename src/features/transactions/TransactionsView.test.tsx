import { act, fireEvent, renderHook, screen, waitFor, within } from "@testing-library/react";
import type {
  AccountsOverview,
  AccountTransaction,
  AccountTransactions,
  CategoryNode,
  Changes,
  PayeeSummary,
  PaymentMethodSummary,
} from "../../bindings";
import { changesGateway } from "../../infra/gateway";
import { useChanges } from "../../infra/useChanges";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { Navigation } from "../../shell/Navigation";
import { useNavigation } from "../../shell/useNavigation";
import { renderWithCache } from "../../test-support";
import { fromCents } from "../../ui/amounts";
import { transactionsGateway } from "./gateway";
import { TransactionsView } from "./TransactionsView";

vi.mock("../../infra/gateway", () => ({
  changesGateway: { onChanges: vi.fn(async () => () => {}) },
}));

vi.mock("./gateway", () => ({
  transactionsGateway: {
    getAccountTransactions: vi.fn(),
    getPaymentMethods: vi.fn(),
    getPayees: vi.fn(),
    getCategories: vi.fn(),
    getAccounts: vi.fn(),
  },
}));

const gateway = vi.mocked(transactionsGateway);
const onBack = vi.fn();
const onShow = vi.fn();

/** The view as the window holds it: the listener of the core's changes, the keyboard help. */
function Window({ navigation = false }: { navigation?: boolean }) {
  useChanges();
  return (
    <>
      <KeyboardHelp />
      {navigation && <Navigation shown="accounts" onShow={onShow} />}
      <TransactionsView accountId="a1" onBack={onBack} onValue={() => {}} />
    </>
  );
}

// Invented data only.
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
          opening_balance: 100_000_000,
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

const payees: PayeeSummary[] = [
  {
    payee_id: "p1",
    name: "Employeur Durand",
    default_category_id: null,
    note: null,
    transaction_count: 1,
  },
  {
    payee_id: "p2",
    name: "Marché couvert",
    default_category_id: null,
    note: null,
    transaction_count: 2,
  },
  {
    payee_id: "p3",
    name: "Pharmacie Centrale",
    default_category_id: null,
    note: null,
    transaction_count: 1,
  },
];

const nodes: CategoryNode[] = [
  {
    category_id: "c1",
    name: "Salaires",
    kind: "income",
    category_group_id: null,
    position: 1,
    level: 1,
    category_count: 0,
    path: ["Salaires"],
  },
  {
    category_id: "c2",
    name: "Alimentation",
    kind: "expense",
    category_group_id: null,
    position: 1,
    level: 1,
    category_count: 1,
    path: ["Alimentation"],
  },
  {
    category_id: "c3",
    name: "Courses",
    kind: "expense",
    category_group_id: "c2",
    position: 1,
    level: 2,
    category_count: 0,
    path: ["Alimentation", "Courses"],
  },
  {
    category_id: "c4",
    name: "Santé",
    kind: "expense",
    category_group_id: null,
    position: 2,
    level: 1,
    category_count: 0,
    path: ["Santé"],
  },
];

const methods: PaymentMethodSummary[] = [
  { payment_method_id: "m1", name: "Virement", transaction_count: 1 },
  { payment_method_id: "m2", name: "Carte", transaction_count: 1 },
];

/**
 * A transaction, its amount and its running balance given in cents; with `category_id`, one
 * transaction line of its amount under that category, unless `lines` are given.
 */
function transaction(
  id: string,
  date: string,
  amount: number,
  balance: number,
  {
    category_id = null,
    ...extra
  }: Partial<AccountTransaction> & { category_id?: string | null } = {},
): AccountTransaction {
  return {
    transaction_id: id,
    transaction_date: date,
    value_date: null,
    payee_id: null,
    lines: [{ category_id, amount: fromCents(amount) }],
    payment_method_id: null,
    amount: fromCents(amount),
    transaction_status: "entered",
    cheque_number: null,
    note: null,
    running_balance: fromCents(balance),
    transfer: null,
    ...extra,
  };
}

const list: AccountTransactions = {
  account_id: "a1",
  real_balance: 343_000_000,
  bank_balance: 354_000_000,
  transactions: [
    transaction("t1", "2026-11-02", 254_000, 354_000, {
      payee_id: "p1",
      category_id: "c1",
      payment_method_id: "m1",
      transaction_status: "reconciled",
    }),
    transaction("t2", "2026-11-05", -6_245, 347_755, {
      payee_id: "p2",
      category_id: "c3",
      payment_method_id: "m2",
      transaction_status: "cleared",
    }),
    transaction("t3", "2026-11-21", -4_755, 343_000, {
      payee_id: "p3",
      category_id: "c4",
      payment_method_id: "m2",
    }),
  ],
};

/**
 * The list with a split transaction between t2 and t3: Courses −87.30 €, Santé −21.40 €,
 * Alimentation −15.90 € (TRV-240 to TRV-260). A line's note is not read (TRV-255).
 */
const withSplit: AccountTransactions = {
  ...list,
  transactions: [
    list.transactions[0],
    list.transactions[1],
    transaction("s", "2026-11-10", -12_460, 335_295, {
      payee_id: "p2",
      payment_method_id: "m2",
      lines: [
        { category_id: "c3", amount: fromCents(-8_730) },
        { category_id: "c4", amount: fromCents(-2_140) },
        { category_id: "c2", amount: fromCents(-1_590) },
      ],
    }),
    list.transactions[2],
  ],
};

/** Every row of the list in its order: a transaction's id, or `id:line` for its lines. */
const drawn = () =>
  [...document.querySelectorAll('[id^="transactions-row-"], [id^="transactions-line-"]')].map(
    (r) =>
      r.id.startsWith("transactions-row-")
        ? r.id.replace("transactions-row-", "")
        : `${r.id.replace("transactions-line-", "").split("-")[0]}:line`,
  );

const empty: AccountTransactions = {
  account_id: "a1",
  real_balance: 100_000_000,
  bank_balance: 100_000_000,
  transactions: [],
};

/** A text with its spaces made plain: the amounts' thin spaces read as spaces. */
const plain = (text: string | null) => (text ?? "").replace(/\s/g, " ");

function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

const row = (id: string) => document.getElementById(`transactions-row-${id}`);

/**
 * The list's width under the test's control (TRV-290): `width` sets what an element measures,
 * `resized` tells the observers. Undone by `vi.unstubAllGlobals` and `width.mockRestore`.
 */
function resizable() {
  const observers: (() => void)[] = [];
  const resized = () => {
    for (const callback of observers) callback();
  };
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        observers.push(callback);
      }
      observe() {}
      disconnect() {}
    },
  );
  const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1_000);
  return { width, resized };
}

/** The transactions shown, in the order of the list. */
const ids = () =>
  [...document.querySelectorAll('[id^="transactions-row-"]')].map((r) =>
    r.id.replace("transactions-row-", ""),
  );

async function shown(data: AccountTransactions = list, navigation = false) {
  gateway.getAccountTransactions.mockResolvedValue(data);
  renderWithCache(<Window navigation={navigation} />);
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  // The view's keys are attached by an effect: let React run it before a key is pressed.
  await act(async () => {});
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(changesGateway.onChanges).mockImplementation(async () => () => {});
  gateway.getAccounts.mockResolvedValue(overview);
  gateway.getPayees.mockResolvedValue(payees);
  gateway.getCategories.mockResolvedValue(nodes);
  gateway.getPaymentMethods.mockResolvedValue(methods);
});

describe("view transactions (TRV)", () => {
  it("TRV-010: the view is loading, its account named, until its transactions are read", async () => {
    gateway.getAccountTransactions.mockReturnValue(new Promise(() => {}));
    renderWithCache(<Window />);
    expect(screen.getByText("Chargement…")).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Compte courant" })).toBeInTheDocument();
    expect(screen.getByText(/Courant$/)).toBeInTheDocument();
    expect(gateway.getAccountTransactions).toHaveBeenCalledWith("a1");
  });

  it("TRV-010: the list shows each transaction's date, payee, category, payment method, amount, status and running balance", async () => {
    await shown();
    const first = within(row("t1") as HTMLElement);
    expect(first.getByText("02/11/2026")).toBeInTheDocument();
    expect(first.getByText("Employeur Durand")).toBeInTheDocument();
    expect(first.getByText("Salaires")).toBeInTheDocument();
    expect(first.getByText("Virement")).toBeInTheDocument();
    expect(first.getByText("Rapprochée")).toBeInTheDocument();
    expect(plain(row("t1")?.textContent ?? null)).toContain("2 540,00 €");
    expect(plain(row("t1")?.textContent ?? null)).toContain("3 540,00 €");
    const second = within(row("t2") as HTMLElement);
    expect(row("t2")).toHaveTextContent("Alimentation › Courses");
    expect(second.getByText("Pointée")).toBeInTheDocument();
    expect(plain(row("t2")?.textContent ?? null)).toContain("62,45 €");
    // #173: an entered transaction shows its status too, with its sign.
    expect(within(row("t3") as HTMLElement).getByText("Saisie")).toBeInTheDocument();
    expect(plain(document.getElementById("transactions-bank-balance")?.textContent ?? null)).toBe(
      "3 540,00 €",
    );
    expect(plain(document.getElementById("transactions-real-balance")?.textContent ?? null)).toBe(
      "3 430,00 €",
    );
    for (const read of [gateway.getPayees, gateway.getCategories, gateway.getPaymentMethods]) {
      expect(read).toHaveBeenCalled();
    }
  });

  it("TRV-010, UXC-270: when the transactions cannot be read, Try again reads them again", async () => {
    gateway.getAccountTransactions.mockRejectedValueOnce({ code: "storage_failure" });
    gateway.getAccountTransactions.mockResolvedValueOnce(list);
    renderWithCache(<Window />);
    expect(await screen.findByText("Impossible de charger ces données.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Réessayer" }));
    expect(await screen.findByText("Employeur Durand")).toBeInTheDocument();
  });

  it("TRV-010, UXC-270: when the account cannot be read, the view says so instead of an unnamed list", async () => {
    gateway.getAccounts.mockRejectedValue({ code: "storage_failure" });
    gateway.getAccountTransactions.mockResolvedValue(list);
    renderWithCache(<Window />);
    expect(await screen.findByText("Impossible de charger ces données.")).toBeInTheDocument();
    await waitFor(() => expect(gateway.getAccountTransactions).toHaveBeenCalled());
    await new Promise((settle) => setTimeout(settle, 50));
    expect(screen.getByText("Impossible de charger ces données.")).toBeInTheDocument();
    expect(screen.queryByText("Employeur Durand")).not.toBeInTheDocument();
  });

  it("TRV-050: an account with no transaction says so", async () => {
    await shown(empty);
    expect(screen.getByText("Ce compte n'a encore aucune transaction.")).toBeInTheDocument();
  });

  it("TRV-040: the last transaction is selected when the view opens", async () => {
    await shown();
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
    expect(row("t1")).toHaveAttribute("aria-selected", "false");
  });

  it("UXC-080: Up and Down move the selection, and stop at the first and the last", async () => {
    await shown();
    press("ArrowDown");
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
    press("ArrowUp");
    expect(row("t2")).toHaveAttribute("aria-selected", "true");
    press("ArrowUp");
    press("ArrowUp");
    expect(row("t1")).toHaveAttribute("aria-selected", "true");
  });

  it("UXC-360: a click on a transaction selects it", async () => {
    await shown();
    fireEvent.click(row("t1") as HTMLElement);
    expect(row("t1")).toHaveAttribute("aria-selected", "true");
    expect(row("t3")).toHaveAttribute("aria-selected", "false");
  });

  it("TRV-020: Escape, or '‹ Comptes', goes back to the view accounts", async () => {
    await shown();
    press("Escape");
    expect(onBack).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Comptes" }));
    expect(onBack).toHaveBeenCalledTimes(2);
  });

  it("TRV-020: Escape goes back from the states empty and load-error too", async () => {
    await shown(empty);
    press("Escape");
    expect(onBack).toHaveBeenCalledTimes(1);
  });

  it("TRV-020, KSV-040: Escape in the keyboard help closes it, and stays in the view", async () => {
    await shown();
    press("F1");
    const help = screen.getByRole("dialog", { name: "Raccourcis clavier" });
    fireEvent.keyDown(help, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(onBack).not.toHaveBeenCalled();
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
  });

  it("KSV-030: the keyboard help lists the view's keys, then Up and Down", async () => {
    await shown();
    press("F1");
    const help = screen.getByRole("dialog", { name: "Raccourcis clavier" });
    const here = within(help).getByRole("heading", { name: "Transactions" }).closest("section");
    expect(here).toHaveTextContent("ComptesÉchap");
    expect(document.getElementById("shell-shortcuts-shared")).toHaveTextContent(
      "Choisir une transaction↑↓",
    );
  });

  it("TRV-080: a renamed payee, or a change to the account's transactions, shows without asking", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    await shown();
    gateway.getPayees.mockResolvedValue([
      { ...payees[0], name: "Employeur Dupont" },
      ...payees.slice(1),
    ]);
    await act(async () =>
      changed({
        changes: [{ domain: "payees", facts: ["payee_renamed"] }],
        everything: false,
      }),
    );
    expect(await screen.findByText("Employeur Dupont")).toBeInTheDocument();
    gateway.getAccountTransactions.mockResolvedValue({
      ...list,
      transactions: list.transactions.slice(0, 2),
    });
    await act(async () =>
      changed({
        changes: [{ domain: "transactions", account_id: "a1", facts: [] }],
        everything: false,
      }),
    );
    await waitFor(() => expect(row("t3")).not.toBeInTheDocument());
    // UXC-100: the selected transaction gone, the one before it is selected.
    expect(row("t2")).toHaveAttribute("aria-selected", "true");
  });

  it("TRV-270-E1, TRV-080-E1: a transfer names the account on its other side, renamed without asking", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    const savings = { ...overview.account_groups[0].accounts[0], account_id: "a2", name: "Livret" };
    const withSavings = (name: string): AccountsOverview => ({
      ...overview,
      account_groups: [
        {
          ...overview.account_groups[0],
          accounts: [overview.account_groups[0].accounts[0], { ...savings, name }],
        },
      ],
    });
    gateway.getAccounts.mockResolvedValue(withSavings("Livret"));
    await shown({
      ...list,
      transactions: [
        transaction("v", "2026-11-02", -50_000, 50_000, {
          transfer: { side: "outgoing", other_account_id: "a2" },
        }),
      ],
    });
    expect(within(row("v") as HTMLElement).getByText("Virement vers Livret")).toBeInTheDocument();
    gateway.getAccounts.mockResolvedValue(withSavings("Épargne"));
    await act(async () =>
      changed({
        changes: [{ domain: "accounts", account_id: "a2", facts: ["account_renamed"] }],
        everything: false,
      }),
    );
    expect(await screen.findByText("Virement vers Épargne")).toBeInTheDocument();
  });

  it("TRV-080: the filters and the sort stay when the core's data changes", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    await shown();
    fireEvent.click(screen.getByRole("button", { name: "Rapprochée" }));
    press("5", { altKey: true, code: "Digit5" });
    expect(ids()).toEqual(["t3", "t2"]);
    gateway.getPayees.mockResolvedValue([
      { ...payees[0], name: "Employeur Dupont" },
      ...payees.slice(1),
    ]);
    gateway.getAccountTransactions.mockResolvedValue({
      ...list,
      transactions: [...list.transactions, transaction("t4", "2026-11-28", -9_000, 334_000)],
    });
    await act(async () =>
      changed({
        changes: [{ domain: "transactions", account_id: "a1", facts: [] }],
        everything: false,
      }),
    );
    await waitFor(() => expect(row("t4")).toBeInTheDocument());
    expect(ids()).toEqual(["t3", "t2", "t4"]);
    expect(screen.getByRole("button", { name: "Rapprochée" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(screen.getByRole("columnheader", { name: /Débit/ })).toHaveAttribute(
      "aria-sort",
      "ascending",
    );
  });

  it("TRV-230, SHV-230: in a filter, Ctrl+B closes the navigation", async () => {
    localStorage.clear();
    const navigation = renderHook(() => useNavigation(false));
    await shown(list, true);
    screen.getByRole("textbox", { name: "Tiers" }).focus();
    press("b", { ctrlKey: true, code: "KeyB" });
    expect(navigation.result.current.open).toBe(false);
  });

  it("TRV-230: in a filter, Up and Down move the selection, Enter does nothing, Ctrl+1 shows a view", async () => {
    await shown(list, true);
    const payee = screen.getByRole("textbox", { name: "Tiers" });
    payee.focus();
    press("ArrowUp");
    expect(row("t2")).toHaveAttribute("aria-selected", "true");
    press("Enter");
    expect(document.activeElement).toBe(payee);
    press("1", { ctrlKey: true, code: "Digit1" });
    expect(onShow).toHaveBeenCalledWith("accounts");
    fireEvent.click(screen.getByRole("button", { name: "Saisie" }));
    const entered = screen.getByRole("button", { name: "Saisie" });
    expect(entered).toHaveAttribute("aria-pressed", "false");
    entered.focus();
    // UXC-230: Space is a toggle button's own key, left to it (not prevented); Enter is taken.
    expect(fireEvent.keyDown(entered, { key: " ", code: "Space" })).toBe(true);
    expect(fireEvent.keyDown(entered, { key: "Enter", code: "Enter" })).toBe(false);
    press("2", { ctrlKey: true, code: "Digit2" });
    expect(onShow).toHaveBeenCalledWith("categories");
    screen.getByLabelText("Date de début").focus();
    press("3", { ctrlKey: true, code: "Digit3" });
    expect(onShow).toHaveBeenCalledWith("payees");
  });

  it("TRV-090, TRV-100, TRV-170: Ctrl+F goes to the filters; a payee typed narrows the list and counts it", async () => {
    await shown();
    press("f", { ctrlKey: true });
    expect(document.activeElement).toBe(screen.getByLabelText("Date de début"));
    fireEvent.change(screen.getByRole("textbox", { name: "Tiers" }), {
      target: { value: "marche" },
    });
    expect(ids()).toEqual(["t2"]);
    expect(screen.getByText("1 sur 3 transactions")).toBeInTheDocument();
    // TRV-200: its own running balance; the balances above stay the account's.
    expect(plain(row("t2")?.textContent ?? "")).toContain("3 477,55 €");
    expect(plain(document.getElementById("transactions-bank-balance")?.textContent ?? "")).toBe(
      "3 540,00 €",
    );
  });

  it("TRV-140, TRV-160: every status starts on, each with its sign; an empty date says From or To", async () => {
    await shown();
    const statuses = screen.getByRole("group", { name: "Statuts des transactions" });
    const sign = { Saisie: "circle-dashed", Pointée: "circle-check", Rapprochée: "circle-check" };
    for (const [name, icon] of Object.entries(sign)) {
      const toggle = within(statuses).getByRole("button", { name });
      expect(toggle).toHaveAttribute("aria-pressed", "true");
      expect(toggle.querySelector(`.lucide-${icon}`)).not.toBeNull();
    }
    expect(row("t1")?.querySelector("[class*=lucide-circle]")).toBeTruthy();
    expect(screen.getByText("Du")).toBeInTheDocument();
    expect(screen.getByText("Au")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Date de début"), { target: { value: "2026-11-05" } });
    expect(screen.queryByText("Du")).toBeNull();
    expect(screen.getByText("Au")).toBeInTheDocument();
  });

  it("TRV-160: dates, category, amounts and statuses narrow the list", async () => {
    await shown();
    const field = (name: string) => screen.getByLabelText(name);
    fireEvent.change(field("Date de début"), { target: { value: "2026-11-05" } });
    expect(ids()).toEqual(["t2", "t3"]);
    fireEvent.change(field("Catégorie"), { target: { value: "aliment" } });
    expect(ids()).toEqual(["t2"]);
    fireEvent.change(field("Catégorie"), { target: { value: "" } });
    fireEvent.change(field("Montant minimum"), { target: { value: "-50" } });
    expect(ids()).toEqual(["t2"]);
    fireEvent.change(field("Montant minimum"), { target: { value: "" } });
    const statuses = screen.getByRole("group", { name: "Statuts des transactions" });
    fireEvent.click(within(statuses).getByRole("button", { name: "Saisie" }));
    expect(ids()).toEqual(["t2"]);
  });

  it("TRV-160, UXC-310: an amount that cannot be read says so and sets no filter", async () => {
    await shown();
    fireEvent.change(screen.getByRole("textbox", { name: "Montant maximum" }), {
      target: { value: "douze" },
    });
    expect(screen.getByText("Saisissez un montant, par exemple 1250,40.")).toBeInTheDocument();
    expect(ids()).toEqual(["t1", "t2", "t3"]);
    expect(screen.queryByText(/sur 3 transactions/)).not.toBeInTheDocument();
  });

  it("TRV-110: Escape in a filter sets it back, goes back to the list, and stays in the view", async () => {
    await shown();
    const payee = screen.getByRole("textbox", { name: "Tiers" });
    fireEvent.change(payee, { target: { value: "marche" } });
    payee.focus();
    press("Escape");
    expect(payee).toHaveValue("");
    expect(ids()).toEqual(["t1", "t2", "t3"]);
    expect(onBack).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(document.getElementById("transactions-list"));
  });

  it("TRV-120, TRV-180: no match says so; Clear filters, or Ctrl+Shift+F, sets every filter back", async () => {
    await shown();
    const payee = screen.getByRole("textbox", { name: "Tiers" });
    fireEvent.change(payee, { target: { value: "garage" } });
    expect(screen.getByText("Aucune transaction ne correspond aux filtres.")).toBeInTheDocument();
    expect(screen.getByText("0 sur 3 transactions")).toBeInTheDocument();
    const clears = screen.getAllByRole("button", { name: "Effacer les filtres" });
    expect(clears).toHaveLength(2);
    fireEvent.click(clears[1]);
    expect(ids()).toEqual(["t1", "t2", "t3"]);
    expect(payee).toHaveValue("");
    fireEvent.change(payee, { target: { value: "garage" } });
    press("F", { ctrlKey: true, shiftKey: true });
    expect(ids()).toEqual(["t1", "t2", "t3"]);
  });

  it("TRV-130, TRV-190: Alt+5 sorts by Debit, again reverses it, the credit last; the heading shows the direction", async () => {
    await shown();
    press("5", { altKey: true, code: "Digit5" });
    expect(ids()).toEqual(["t3", "t2", "t1"]);
    const debit = screen.getByRole("columnheader", { name: /Débit/ });
    expect(debit).toHaveAttribute("aria-sort", "ascending");
    expect(debit.querySelector(".lucide-arrow-up")).not.toBeNull();
    press("5", { altKey: true, code: "Digit5" });
    expect(ids()).toEqual(["t2", "t3", "t1"]);
    expect(debit).toHaveAttribute("aria-sort", "descending");
    // A click on a heading sorts too: the date, ascending, is the transaction order.
    fireEvent.click(screen.getByRole("button", { name: /Date/ }));
    expect(ids()).toEqual(["t1", "t2", "t3"]);
    expect(screen.queryByRole("button", { name: /Solde/ })).not.toBeInTheDocument();
  });

  it("TRV-130-E1, TRV-130-E2: Alt+7 sorts by status, Alt+6 by Credit", async () => {
    await shown();
    press("7", { altKey: true, code: "Digit7" });
    expect(screen.getByRole("columnheader", { name: /Statut/ })).toHaveAttribute(
      "aria-sort",
      "ascending",
    );
    press("6", { altKey: true, code: "Digit6" });
    expect(screen.getByRole("columnheader", { name: /Crédit/ })).toHaveAttribute(
      "aria-sort",
      "ascending",
    );
    expect(ids()).toEqual(["t1", "t2", "t3"]);
  });

  it("TRV-280-E1, E2, E3: an amount shows without its sign in Debit or Credit, a line by its own sign", async () => {
    await shown({
      ...list,
      transactions: [
        transaction("pay", "2026-11-02", -1_845, 0),
        transaction("salary", "2026-11-03", 285_000, 0),
        transaction("split", "2026-11-04", -5_000, 0, {
          lines: [
            { category_id: "c3", amount: fromCents(-6_200) },
            { category_id: "c4", amount: fromCents(1_200) },
          ],
        }),
      ],
    });
    const cells = (element: HTMLElement | null) =>
      [...(element?.querySelectorAll("td") ?? [])].map((cell) => plain(cell.textContent));
    // Date, payee, category, payment method, Debit, Credit, status, balance.
    expect(cells(row("pay")).slice(4, 6)).toEqual(["18,45 €", ""]);
    expect(cells(row("salary")).slice(4, 6)).toEqual(["", "2 850,00 €"]);
    const credit = row("salary")?.querySelectorAll("td")[5]?.firstElementChild;
    expect(credit).toHaveAttribute("data-tone", "positive");
    const debit = row("pay")?.querySelectorAll("td")[4]?.firstElementChild;
    expect(debit).toHaveAttribute("data-tone", "neutral");
    expect(cells(document.getElementById("transactions-line-split-0")).slice(4, 6)).toEqual([
      "62,00 €",
      "",
    ]);
    expect(cells(document.getElementById("transactions-line-split-1")).slice(4, 6)).toEqual([
      "",
      "12,00 €",
    ]);
  });

  it("TRV-280-E4: an amount that rounds to zero reads 0,00 in Debit", async () => {
    await shown({
      ...list,
      transactions: [transaction("tiny", "2026-11-02", 0, 0, { amount: -400 })],
    });
    const cells = [...(row("tiny")?.querySelectorAll("td") ?? [])].map((cell) =>
      plain(cell.textContent),
    );
    expect(cells.slice(4, 6)).toEqual(["0,00 €", ""]);
  });

  it("TRV-290-E1, E2, E3, TRV-310-E1: a narrow list leaves the payment method out, Alt+4 does nothing, its sort stays", async () => {
    const { width, resized } = resizable();
    try {
      await shown();
      press("4", { altKey: true, code: "Digit4" });
      const method = () => screen.queryByRole("columnheader", { name: /Mode/ });
      expect(method()).toHaveAttribute("aria-sort", "ascending");
      width.mockReturnValue(800);
      act(() => resized());
      // TRV-290-E1, E3: no payment method column; the sort by it stays.
      expect(method()).not.toBeInTheDocument();
      expect(within(row("t1") as HTMLElement).queryByText("Virement")).toBeNull();
      expect(ids()).toEqual(["t2", "t3", "t1"]);
      // TRV-290-E2: Alt+4 does nothing.
      press("4", { altKey: true, code: "Digit4" });
      expect(ids()).toEqual(["t2", "t3", "t1"]);
      // TRV-310-E1: wide again, the column is back.
      width.mockReturnValue(1_000);
      act(() => resized());
      expect(method()).toHaveAttribute("aria-sort", "ascending");
    } finally {
      width.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it("TRV-230, TRV-300: in a filter, Alt+5 and Alt+7 sort; a filtered list goes narrow, where Alt+4 does nothing", async () => {
    const { width, resized } = resizable();
    try {
      await shown();
      const payee = screen.getByRole("textbox", { name: "Tiers" });
      payee.focus();
      fireEvent.change(payee, { target: { value: "a" } });
      const heading = (name: RegExp) => screen.queryByRole("columnheader", { name });
      // TRV-300: `filtered` becomes `narrow`.
      width.mockReturnValue(800);
      act(() => resized());
      expect(heading(/Mode/)).not.toBeInTheDocument();
      press("5", { altKey: true, code: "Digit5" });
      expect(heading(/Débit/)).toHaveAttribute("aria-sort", "ascending");
      press("4", { altKey: true, code: "Digit4" });
      expect(heading(/Débit/)).toHaveAttribute("aria-sort", "ascending");
      press("7", { altKey: true, code: "Digit7" });
      expect(heading(/Statut/)).toHaveAttribute("aria-sort", "ascending");
      expect(document.activeElement).toBe(payee);
    } finally {
      width.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it("TRV-210: the selection stays under sorts; a hidden one passes it on (UXC-100)", async () => {
    await shown();
    press("5", { altKey: true, code: "Digit5" });
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
    fireEvent.change(screen.getByRole("textbox", { name: "Tiers" }), {
      target: { value: "marche" },
    });
    expect(row("t2")).toHaveAttribute("aria-selected", "true");
  });

  it("TRV-210: with none selected, the last shown in transaction order is, whatever the sort", async () => {
    await shown();
    press("5", { altKey: true, code: "Digit5" });
    const payee = screen.getByRole("textbox", { name: "Tiers" });
    fireEvent.change(payee, { target: { value: "garage" } });
    fireEvent.change(payee, { target: { value: "" } });
    expect(ids()).toEqual(["t3", "t2", "t1"]);
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
  });

  it("#98: the heading is never empty while the account loads", async () => {
    gateway.getAccounts.mockReturnValue(new Promise(() => {}));
    gateway.getAccountTransactions.mockResolvedValue(list);
    renderWithCache(<Window />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Transactions");
  });

  it("#98: the selected transaction is a row of a grid, announced as selected", async () => {
    await shown();
    const grid = screen.getByRole("grid", { name: "Transactions" });
    const selected = within(grid)
      .getAllByRole("row")
      .filter((r) => r.getAttribute("aria-selected") === "true");
    expect(selected.map((r) => r.id)).toEqual(["transactions-row-t3"]);
  });

  it("TRV-240-E1, TRV-245-E1, TRV-250-E1, TRV-255-E1: a split transaction shows its lines under it, without their notes", async () => {
    await shown(withSplit);
    const split = within(row("s") as HTMLElement);
    expect(split.getByText("Ventilée · 3 lignes")).toBeInTheDocument();
    // One transaction line: its category is the transaction's, and no line is shown apart.
    expect(row("t2")).toHaveTextContent("Alimentation › Courses");
    expect(drawn()).toEqual(["t1", "t2", "s", "s:line", "s:line", "s:line", "t3"]);
    const lines = [0, 1, 2].map((i) => document.getElementById(`transactions-line-s-${i}`));
    // Each line shows its category and its amount, nothing else: no note, date or status.
    expect(lines.map((l) => plain(l?.textContent ?? null))).toEqual([
      "Alimentation › Courses87,30 €",
      "Santé21,40 €",
      "Alimentation15,90 €",
    ]);
  });

  it("TRV-250-E2, TRV-190-E1: a sort keeps the lines under their transaction; by category, a split one comes last with the uncategorised", async () => {
    await shown({
      ...withSplit,
      transactions: [...withSplit.transactions, transaction("u", "2026-11-25", -1_000, 342_000)],
    });
    press("5", { altKey: true, code: "Digit5" });
    expect(drawn()).toEqual(["u", "t3", "t2", "s", "s:line", "s:line", "s:line", "t1"]);
    press("3", { altKey: true, code: "Digit3" });
    expect(drawn()).toEqual(["t2", "t1", "t3", "s", "s:line", "s:line", "s:line", "u"]);
    press("3", { altKey: true, code: "Digit3" });
    expect(drawn()).toEqual(["t3", "t1", "t2", "s", "s:line", "s:line", "s:line", "u"]);
    expect(within(row("s") as HTMLElement).getByText("Ventilée · 3 lignes")).toBeInTheDocument();
  });

  it("TRV-160-E1, TRV-250-E3, TRV-160-E3: a line's category admits its transaction, shown whole; a line's amount does not", async () => {
    await shown(withSplit);
    const field = (name: string) => screen.getByLabelText(name);
    fireEvent.change(field("Catégorie"), { target: { value: "santé" } });
    expect(drawn()).toEqual(["s", "s:line", "s:line", "s:line", "t3"]);
    fireEvent.change(field("Catégorie"), { target: { value: "" } });
    fireEvent.change(field("Montant minimum"), { target: { value: "87,30" } });
    fireEvent.change(field("Montant maximum"), { target: { value: "87,30" } });
    expect(drawn()).toEqual([]);
  });

  it("TRV-260-E1, TRV-260-E2, TRV-260-E3: Up and Down pass over the lines; a click on a line selects its transaction", async () => {
    await shown(withSplit);
    fireEvent.click(row("t2") as HTMLElement);
    press("ArrowDown");
    expect(row("s")).toHaveAttribute("aria-selected", "true");
    press("ArrowDown");
    expect(row("t3")).toHaveAttribute("aria-selected", "true");
    const line = document.getElementById("transactions-line-s-1") as HTMLElement;
    expect(line).not.toHaveAttribute("aria-selected");
    fireEvent.click(line);
    expect(row("s")).toHaveAttribute("aria-selected", "true");
    expect(row("t3")).toHaveAttribute("aria-selected", "false");
  });

  it("TRV-260: the list scrolls down to show a selected split transaction with its lines", async () => {
    const plainOnes = (prefix: string, count: number) =>
      Array.from({ length: count }, (_, i) => transaction(`${prefix}${i}`, "2026-11-02", -100, 0));
    const split = withSplit.transactions[2];
    await shown({
      ...list,
      transactions: [...plainOnes("a", 60), split, ...plainOnes("z", 10)],
    });
    const scroller = document.getElementById("transactions-list") as HTMLElement;
    for (let step = 0; step < 80; step++) press("ArrowUp");
    expect(row("a0")).toHaveAttribute("aria-selected", "true");
    for (let step = 0; step < 60; step++) press("ArrowDown");
    expect(row("s")).toHaveAttribute("aria-selected", "true");
    // 30 rows of 32 pixels in a list not measured: the heading, s at the 61st row and its 3 lines
    // end at row 65, so the list scrolls to its 35th row, not to s's alone (the 32nd).
    expect(scroller.scrollTop).toBe(35 * 32);
  });

  it("TRV-220: with 10,000 transactions a filter and a sort show their result fast", async () => {
    const many: AccountTransactions = {
      ...list,
      transactions: Array.from({ length: 10_000 }, (_, index) =>
        transaction(`n${index}`, "2026-11-02", -100 - index, -100 * (index + 1), {
          payee_id: index % 2 ? "p2" : "p3",
          category_id: "c3",
          payment_method_id: "m2",
        }),
      ),
    };
    gateway.getAccountTransactions.mockResolvedValue(many);
    renderWithCache(<Window />);
    await waitFor(() => expect(row("n9999")).toBeInTheDocument());
    await act(async () => {});
    const filtering = performance.now();
    fireEvent.change(screen.getByRole("textbox", { name: "Tiers" }), {
      target: { value: "pharma" },
    });
    expect(screen.getByText("5000 sur 10000 transactions")).toBeInTheDocument();
    const filtered = performance.now() - filtering;
    const sorting = performance.now();
    press("2", { altKey: true, code: "Digit2" });
    const sorted = performance.now() - sorting;
    // TRV-220: 200 milliseconds in the window; loosely, here.
    expect(filtered).toBeLessThan(400);
    expect(sorted).toBeLessThan(400);
  });

  it("TRV-060, TRV-070, UXC-085: with 10,000 transactions the list opens, and Up and Down move fast", async () => {
    const many: AccountTransactions = {
      ...list,
      transactions: Array.from({ length: 10_000 }, (_, index) =>
        transaction(`n${index}`, "2026-11-02", -100, -100 * (index + 1), {
          payee_id: "p2",
          category_id: "c3",
          payment_method_id: "m2",
        }),
      ),
    };
    gateway.getAccountTransactions.mockResolvedValue(many);
    const opening = performance.now();
    renderWithCache(<Window />);
    await waitFor(() => expect(row("n9999")).toBeInTheDocument());
    const opened = performance.now() - opening;
    await act(async () => {});
    // TRV-040: the last is selected and shown; only the rows in view are drawn.
    expect(row("n9999")).toHaveAttribute("aria-selected", "true");
    expect(screen.getAllByRole("row").length).toBeLessThan(100);
    // A loose bound for a test environment slower than the window (TRV-060: one second).
    expect(opened).toBeLessThan(2_000);

    const moving = performance.now();
    for (let step = 0; step < 50; step++) press("ArrowUp");
    const moved = (performance.now() - moving) / 50;
    expect(row("n9949")).toHaveAttribute("aria-selected", "true");
    // TRV-070: 100 milliseconds a key in the window; loosely, here.
    expect(moved).toBeLessThan(100);
    for (let step = 0; step < 60; step++) press("ArrowDown");
    expect(row("n9999")).toHaveAttribute("aria-selected", "true");
  });
});
