import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import type {
  AccountOverview,
  AccountTransaction,
  AccountType,
  ValuationOverview,
} from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { transactionsGateway } from "./gateway";
import { TransactionsView } from "./TransactionsView";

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
const onValue = vi.fn();

// Invented data only.
const EURO = 100_000;
const worth: ValuationOverview = {
  amount: 12_000 * EURO,
  valuation_date: "2026-12-19",
  has_later_transactions: false,
  difference: 2_000 * EURO,
};

const paid: AccountTransaction = {
  transaction_id: "t1",
  transaction_date: "2026-06-01",
  value_date: null,
  payee_id: null,
  lines: [{ category_id: null, amount: 10_000 * EURO }],
  payment_method_id: null,
  amount: 10_000 * EURO,
  transaction_status: "entered",
  cheque_number: null,
  note: null,
  running_balance: 10_000 * EURO,
  transfer: { side: "incoming", other_account_id: "a2" },
};

const plain = (text: string | null | undefined) => (text ?? "").replace(/\s/g, " ");
const band = () => plain(document.querySelector("header")?.textContent);

async function shown(
  valuation: ValuationOverview | null,
  {
    transactions = [paid],
    account_type = "investment",
  }: { transactions?: AccountTransaction[]; account_type?: AccountType } = {},
) {
  const balances = {
    real_balance: (valuation ? 12_000 : 10_000) * EURO,
    bank_balance: 10_000 * EURO,
  };
  const account: AccountOverview = {
    account_id: "a1",
    name: "PEA",
    account_group_id: "g1",
    position: 1,
    account_type,
    bank_id: null,
    holder_ids: [],
    account_number: null,
    note: null,
    opening_date: "2026-01-01",
    opening_balance: 0,
    overdraft_limit: null,
    left_out_of_totals: false,
    account_state: "open",
    valuation,
    ...balances,
  };
  gateway.getAccounts.mockResolvedValue({
    account_groups: [
      {
        account_group_id: "g1",
        name: "Placements",
        position: 1,
        account_group_total: balances,
        accounts: [account],
      },
    ],
    overall_total: balances,
  });
  gateway.getAccountTransactions.mockResolvedValue({ account_id: "a1", ...balances, transactions });
  renderWithCache(
    <>
      <KeyboardHelp />
      <TransactionsView accountId="a1" onBack={() => {}} onValue={onValue} />
    </>,
  );
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  // The view's keys are attached by an effect: let React run it before a key is pressed.
  await act(async () => {});
  return account;
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.getPayees.mockResolvedValue([]);
  gateway.getCategories.mockResolvedValue([]);
  gateway.getPaymentMethods.mockResolvedValue([]);
});

describe("view transactions, an investment account (TRV)", () => {
  it("TRV-320, TRV-340, TRV-360: its value, what is paid in, and the difference", async () => {
    const account = await shown(worth);
    expect(band()).toContain("Versé10 000,00 €");
    expect(band()).toContain("Valeur au 19/12/202612 000,00 €");
    expect(band()).not.toContain("Solde");
    const text = document.getElementById("transactions-investment-text");
    expect(plain(text?.textContent)).toBe("Écart avec le versé : +2 000,00 €");
    fireEvent.click(screen.getByRole("button", { name: /Mettre à jour la valeur…/ }));
    expect(onValue).toHaveBeenCalledWith(account);
  });

  it("TRV-350, TRV-360: with no value typed, it is worth what is paid in", async () => {
    await shown(null);
    expect(band()).toContain("Valeur, pas encore saisie10 000,00 €");
    expect(screen.getByText(/Sans valeur saisie, le placement vaut/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Saisir la valeur…/ })).toBeInTheDocument();
  });

  it("TRV-360: a later transfer is said beside the value's date", async () => {
    await shown({ ...worth, has_later_transactions: true });
    expect(band()).toContain("Valeur au 19/12/2026, et virements depuis");
  });

  it("TRV-360, TRV-050: an investment with no transaction keeps its amounts", async () => {
    await shown(worth, { transactions: [] });
    expect(screen.getByText("Ce compte n'a encore aucune transaction.")).toBeInTheDocument();
    expect(band()).toContain("Valeur au 19/12/2026");
    expect(screen.getByRole("button", { name: /Mettre à jour/ })).toBeInTheDocument();
  });

  it("TRV-330, TRV-230, TRV-360: Ctrl+U opens the value, from a filter that admits nothing too", async () => {
    const account = await shown(worth);
    const payee = screen.getByLabelText("Tiers");
    payee.focus();
    fireEvent.change(payee, { target: { value: "introuvable" } });
    expect(band()).toContain("Valeur au 19/12/2026");
    fireEvent.keyDown(payee, { key: "u", ctrlKey: true });
    expect(onValue).toHaveBeenCalledWith(account);
  });

  it("TRV-330: Ctrl+U does nothing on another account, which shows its balances", async () => {
    await shown(null, { account_type: "savings" });
    fireEvent.keyDown(document.body, { key: "u", ctrlKey: true });
    expect(onValue).not.toHaveBeenCalled();
    expect(band()).toContain("Solde banque");
    expect(document.getElementById("transactions-value")).toBeNull();
  });

  it("KSV-030: the keyboard help lists Ctrl+U on an investment", async () => {
    await shown(worth);
    fireEvent.keyDown(document.body, { key: "F1" });
    const help = await screen.findByRole("dialog");
    expect(help).toHaveTextContent("Mettre à jour la valeur…");
  });
});
