import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { AccountLists, AccountOverview, AccountsOverview } from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { AccountsView } from "./AccountsView";
import { accountsGateway } from "./gateway";
import { today } from "./presenter";

vi.mock("./gateway", () => ({
  accountsGateway: {
    prepareFirstStart: vi.fn(),
    getAccounts: vi.fn(),
    getAccountLists: vi.fn(),
    createAccount: vi.fn(),
    checkAccount: vi.fn(),
    changeAccount: vi.fn(),
    setValuation: vi.fn(),
    checkValuation: vi.fn(),
    removeValuation: vi.fn(),
  },
}));

const gateway = vi.mocked(accountsGateway);

// Invented data only.
const EURO = 100_000;

function account(id: string, name: string, extra: Partial<AccountOverview> = {}): AccountOverview {
  return {
    account_id: id,
    name,
    account_group_id: "g1",
    position: Number(id.slice(1)),
    account_type: "investment",
    bank_id: null,
    holder_ids: [],
    account_number: null,
    note: null,
    opening_date: "2026-01-01",
    opening_balance: 0,
    overdraft_limit: null,
    left_out_of_totals: false,
    account_state: "open",
    valuation: null,
    real_balance: 10_000 * EURO,
    bank_balance: 10_000 * EURO,
    ...extra,
  };
}

const valued = account("a1", "PEA", {
  real_balance: 12_000 * EURO,
  valuation: {
    amount: 12_000 * EURO,
    valuation_date: "2026-06-30",
    has_later_transactions: false,
    difference: 2_000 * EURO,
  },
});
const unvalued = account("a1", "PEA");
const current = account("a1", "Courant", { account_type: "current" });

const lists: AccountLists = {
  account_groups: [{ account_group_id: "g1", name: "Placements", position: 1, account_count: 1 }],
  banks: [],
  holders: [],
};

function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

const plain = (text: string | null) => (text ?? "").replace(/\s/g, " ");
const row = (id = "a1") => plain(document.getElementById(`accounts-row-${id}`)?.textContent ?? "");

async function shown(...accounts: AccountOverview[]) {
  const totals = { real_balance: 0, bank_balance: 0 };
  const overview: AccountsOverview = {
    account_groups: [
      {
        account_group_id: "g1",
        name: "Placements",
        position: 1,
        account_group_total: totals,
        accounts,
      },
    ],
    overall_total: totals,
  };
  gateway.getAccounts.mockResolvedValue(overview);
  renderWithCache(
    <>
      <KeyboardHelp />
      <AccountsView onOpen={() => {}} />
    </>,
  );
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  // The view's keys are attached by an effect: let React run it before a key is pressed.
  await act(async () => {});
}

async function valueDialog() {
  press("u", { ctrlKey: true });
  const dialog = within(await screen.findByRole("dialog", { name: "Valeur de « PEA »" }));
  return {
    ...dialog,
    value: dialog.getByLabelText<HTMLInputElement>("Valeur"),
    date: dialog.getByLabelText<HTMLInputElement>("Au"),
  };
}

const type = (field: HTMLElement, value: string) => fireEvent.change(field, { target: { value } });

async function accountDialog(name = "Modifier « PEA »") {
  press("F2");
  return within(await screen.findByRole("dialog", { name }));
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.prepareFirstStart.mockResolvedValue(null);
  gateway.getAccountLists.mockResolvedValue(lists);
  for (const call of [
    gateway.createAccount,
    gateway.checkAccount,
    gateway.changeAccount,
    gateway.setValuation,
    gateway.checkValuation,
    gateway.removeValuation,
  ]) {
    call.mockResolvedValue(null as never);
  }
});

describe("view accounts, the investments (ACV)", () => {
  it("ACV-650, ACV-S1, ACV-S3: a row says what its value holds, and what is paid in", async () => {
    const later = account("a2", "Assurance vie", {
      valuation: { ...valued.valuation, has_later_transactions: true } as never,
    });
    await shown(valued, later, account("a3", "CTO"), { ...current, account_id: "a4" });
    expect(row("a1")).toContain("valeur au 30/06/2026");
    expect(row("a1")).not.toContain("virements depuis");
    expect(row("a1")).toContain("versé10 000,00 €12 000,00 €");
    expect(row("a2")).toContain("valeur au 30/06/2026, et virements depuis");
    expect(row("a3")).toContain("valeur non saisie");
    expect(row("a4")).not.toContain("valeur");
    expect(row("a4")).not.toContain("versé");
  });

  it("ACV-580, ACV-590, ACV-620, ACV-630, ACV-S2: the first value typed is today's", async () => {
    await shown(unvalued);
    const dialog = await valueDialog();
    expect(dialog.value).toHaveValue("");
    expect(dialog.value).toHaveFocus();
    expect(dialog.date).toHaveValue(today());
    type(dialog.value, "4600");
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.setValuation).toHaveBeenCalledWith("a1", 4_600 * EURO, today());
  });

  it("ACV-620, ACV-630: a value held shows with its date, today's once it is changed", async () => {
    await shown(valued);
    const dialog = await valueDialog();
    expect(dialog.value).toHaveValue("12000,00");
    expect(dialog.date).toHaveValue("2026-06-30");
    type(dialog.value, "13000");
    expect(dialog.date).toHaveValue(today());
  });

  it("ACV-630: a date the owner typed stays when the value changes", async () => {
    await shown(valued);
    const dialog = await valueDialog();
    type(dialog.date, "2026-09-30");
    type(dialog.value, "13000");
    expect(dialog.date).toHaveValue("2026-09-30");
    press("Enter");
    await waitFor(() =>
      expect(gateway.setValuation).toHaveBeenCalledWith("a1", 13_000 * EURO, "2026-09-30"),
    );
  });

  it("ACV-590, ACV-S4: an emptied value is removed, whatever the date", async () => {
    await shown(valued);
    const dialog = await valueDialog();
    type(dialog.value, "");
    type(dialog.date, "");
    fireEvent.click(dialog.getByRole("button", { name: /Enregistrer/ }));
    await waitFor(() => expect(gateway.removeValuation).toHaveBeenCalledWith("a1"));
    expect(gateway.setValuation).not.toHaveBeenCalled();
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("ACV-600, ACV-690, UXC-190: a negative value and an unreadable date are refused together", async () => {
    gateway.checkValuation.mockRejectedValue({
      code: "refused",
      refusals: ["negative_valuation"],
    });
    await shown(valued);
    const dialog = await valueDialog();
    type(dialog.value, "-5");
    type(dialog.date, "");
    press("Enter", { ctrlKey: true });
    expect(await dialog.findByText("La valeur ne peut pas être négative.")).toBeInTheDocument();
    expect(dialog.getByText("Saisissez une date valide.")).toBeInTheDocument();
    expect(dialog.value).toHaveFocus();
    expect(gateway.setValuation).not.toHaveBeenCalled();
    // UXC-240: a field's message goes when it changes, the other's stays.
    type(dialog.value, "5");
    expect(dialog.queryByText("La valeur ne peut pas être négative.")).not.toBeInTheDocument();
    expect(dialog.getByText("Saisissez une date valide.")).toBeInTheDocument();
  });

  it("ACV-600, UXC-280: the core's refusal shows at the value, any other failure in the dialog", async () => {
    gateway.setValuation
      .mockRejectedValueOnce({ code: "refused", refusals: ["negative_valuation"] })
      .mockRejectedValueOnce({ code: "storage_failure" });
    await shown(valued);
    const dialog = await valueDialog();
    type(dialog.value, "1 2x");
    press("Enter");
    expect(await dialog.findByText(/Saisissez un montant/)).toBeInTheDocument();
    type(dialog.value, "-5");
    press("Enter");
    expect(await dialog.findByText("La valeur ne peut pas être négative.")).toBeInTheDocument();
    type(dialog.value, "5");
    press("Enter");
    expect(await dialog.findByRole("alert")).toBeInTheDocument();
    expect(dialog.value).toHaveValue("5");
  });

  it("UXC-020: Escape closes the value dialog and changes nothing", async () => {
    await shown(valued);
    const dialog = await valueDialog();
    type(dialog.value, "1");
    press("Escape");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(gateway.setValuation).not.toHaveBeenCalled();
  });

  it("ACV-410, ACV-580: the menu's Value… opens the value", async () => {
    await shown(valued);
    fireEvent.contextMenu(document.getElementById("accounts-row-a1") as HTMLElement);
    fireEvent.click(await screen.findByRole("menuitem", { name: /Valeur…/ }));
    expect(await screen.findByRole("dialog", { name: "Valeur de « PEA »" })).toBeInTheDocument();
  });

  it("ACV-670: another account has no Value… and Ctrl+U does nothing on it", async () => {
    await shown(current);
    press("u", { ctrlKey: true });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.contextMenu(document.getElementById("accounts-row-a1") as HTMLElement);
    expect(await screen.findByRole("menuitem", { name: /Modifier/ })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: /Valeur/ })).not.toBeInTheDocument();
  });

  it("KSV-030: the keyboard help lists Ctrl+U on an investment", async () => {
    await shown(valued);
    press("F1");
    expect(await screen.findByText("Saisir la valeur du placement")).toBeInTheDocument();
  });

  it("ACV-610, ACV-660, ACV-680: the fields follow the type, what was typed stays", async () => {
    await shown(current);
    press("n", { ctrlKey: true });
    const dialog = within(await screen.findByRole("dialog", { name: "Nouveau compte" }));
    type(dialog.getByLabelText("Nom"), "PEA");
    type(dialog.getByLabelText("Solde d'ouverture"), "250");
    // Unreadable, but an investment has none: it stops nothing (ACC-167).
    type(dialog.getByLabelText("Découvert autorisé"), "abc");
    type(dialog.getByLabelText("Type"), "investment");
    expect(dialog.getByLabelText("Déjà versé")).toHaveValue("250");
    expect(dialog.queryByLabelText("Découvert autorisé")).not.toBeInTheDocument();
    expect(dialog.getByText(/ne reçoit que des virements/)).toBeInTheDocument();
    type(dialog.getByLabelText("Type"), "savings");
    expect(dialog.getByLabelText("Solde d'ouverture")).toHaveValue("250");
    expect(dialog.getByLabelText("Découvert autorisé")).toBeInTheDocument();
    type(dialog.getByLabelText("Type"), "investment");
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(gateway.createAccount).toHaveBeenCalledWith(
        expect.objectContaining({
          name: "PEA",
          account_type: "investment",
          opening_balance: 250 * EURO,
          overdraft_limit: null,
        }),
      ),
    );
  });

  it("ACV-S7, ACV-610, ACV-660: an account changed to an investment loses its limit, unasked", async () => {
    await shown({ ...current, overdraft_limit: 500 * EURO });
    const dialog = await accountDialog("Modifier « Courant »");
    type(dialog.getByLabelText("Type"), "investment");
    expect(dialog.queryByLabelText("Découvert autorisé")).not.toBeInTheDocument();
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.changeAccount).toHaveBeenCalledWith(
      "a1",
      expect.objectContaining({ account_type: "investment", overdraft_limit: null }),
    );
  });

  it("ACV-640, ACV-S5: an account with expenses cannot become an investment", async () => {
    gateway.changeAccount.mockRejectedValue({
      code: "refused",
      refusals: ["holds_plain_transactions"],
    });
    await shown(current);
    const dialog = await accountDialog("Modifier « Courant »");
    type(dialog.getByLabelText("Type"), "investment");
    press("Enter", { ctrlKey: true });
    const message = "Ce compte contient des dépenses ou des revenus";
    expect(await dialog.findByText(new RegExp(message))).toBeInTheDocument();
    expect(dialog.getByLabelText("Type")).toHaveFocus();
    type(dialog.getByLabelText("Type"), "savings");
    expect(dialog.queryByText(new RegExp(message))).not.toBeInTheDocument();
  });

  it("ACV-700, ACV-710, ACV-730, ACV-S6: a type that erases the value is asked first", async () => {
    await shown(valued);
    const dialog = await accountDialog();
    type(dialog.getByLabelText("Type"), "savings");
    press("Enter", { ctrlKey: true });
    const question = await screen.findByRole("dialog", { name: "Effacer la valeur de « PEA » ?" });
    expect(plain(question.textContent)).toContain(
      "Sa valeur de 12 000,00 € au 30/06/2026 sera effacée : seul un placement en a une.",
    );
    expect(gateway.changeAccount).not.toHaveBeenCalled();
    expect(within(question).getByRole("button", { name: /Changer le type/ })).toHaveFocus();
    press("Enter");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.changeAccount).toHaveBeenCalledWith(
      "a1",
      expect.objectContaining({ account_type: "savings" }),
    );
  });

  it("ACV-720, ACV-S9: Escape goes back to the account, what was typed kept", async () => {
    await shown(valued);
    const dialog = await accountDialog();
    type(dialog.getByLabelText("Nom"), "Livret");
    type(dialog.getByLabelText("Type"), "savings");
    press("Enter", { ctrlKey: true });
    await screen.findByRole("dialog", { name: /Effacer la valeur/ });
    press("Escape");
    expect(screen.queryByRole("dialog", { name: /Effacer la valeur/ })).not.toBeInTheDocument();
    expect(dialog.getByLabelText("Nom")).toHaveValue("Livret");
    expect(dialog.getByLabelText("Type")).toHaveValue("savings");
    expect(gateway.changeAccount).not.toHaveBeenCalled();
  });

  it("ACV-080, ACV-700: refused values show before the question is asked", async () => {
    gateway.checkAccount.mockRejectedValue({ code: "refused", refusals: ["name_empty"] });
    await shown(valued);
    const dialog = await accountDialog();
    type(dialog.getByLabelText("Nom"), "");
    type(dialog.getByLabelText("Type"), "savings");
    press("Enter", { ctrlKey: true });
    expect(await dialog.findByText("Saisissez un nom.")).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: /Effacer/ })).not.toBeInTheDocument();
  });
});
