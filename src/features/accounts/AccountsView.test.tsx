import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type {
  AccountLists,
  AccountOverview,
  AccountsOverview,
  Changes,
  PaymentMethodSummary,
} from "../../bindings";
import { changesGateway } from "../../infra/gateway";
import i18n from "../../infra/i18n/config";
import { useChanges } from "../../infra/useChanges";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { layOut, renderWithCache } from "../../test-support";
import { AccountsView } from "./AccountsView";
import { accountsGateway } from "./gateway";

vi.mock("../../infra/gateway", () => ({
  changesGateway: { onChanges: vi.fn(async () => () => {}) },
}));

/** The view as the window holds it: with the one listener of the core's changes. */
function Window({ cameFrom }: { cameFrom?: string }) {
  useChanges();
  return <AccountsView onOpen={open} cameFrom={cameFrom} />;
}

const open = vi.fn();

vi.mock("./gateway", () => ({
  accountsGateway: {
    prepareFirstStart: vi.fn(),
    getAccounts: vi.fn(),
    getAccountLists: vi.fn(),
    createAccountGroup: vi.fn(),
    renameAccountGroup: vi.fn(),
    reorderAccountGroup: vi.fn(),
    deleteAccountGroup: vi.fn(),
    createBank: vi.fn(),
    renameBank: vi.fn(),
    deleteBank: vi.fn(),
    createHolder: vi.fn(),
    renameHolder: vi.fn(),
    deleteHolder: vi.fn(),
    createAccount: vi.fn(),
    checkAccount: vi.fn(),
    changeAccount: vi.fn(),
    reorderAccount: vi.fn(),
    closeAccount: vi.fn(),
    reopenAccount: vi.fn(),
    getPaymentMethods: vi.fn(),
    createPaymentMethod: vi.fn(),
    renamePaymentMethod: vi.fn(),
    deletePaymentMethod: vi.fn(),
  },
}));

const gateway = vi.mocked(accountsGateway);

// Invented data only.
function account(
  id: string,
  name: string,
  group: string,
  position: number,
  extra: Partial<AccountOverview> = {},
): AccountOverview {
  return {
    account_id: id,
    name,
    account_group_id: group,
    position,
    account_type: "current",
    bank_id: null,
    holder_ids: ["me"],
    account_number: null,
    note: null,
    opening_date: "2026-11-28",
    opening_balance: 10_000_000,
    overdraft_limit: null,
    left_out_of_totals: false,
    account_state: "open",
    real_balance: 10_000_000,
    bank_balance: 10_000_000,
    ...extra,
  };
}

const totals = { real_balance: 20_000_000, bank_balance: 20_000_000 };

const overview: AccountsOverview = {
  account_groups: [
    {
      account_group_id: "g1",
      name: "Courant",
      position: 1,
      account_group_total: totals,
      accounts: [
        account("a1", "Compte courant", "g1", 1),
        account("a2", "Compte joint", "g1", 2),
        account("a3", "Ancien compte", "g1", 3, { account_state: "closed" }),
      ],
    },
    {
      account_group_id: "g2",
      name: "Épargne court terme",
      position: 2,
      account_group_total: { real_balance: 0, bank_balance: 0 },
      accounts: [],
    },
  ],
  overall_total: totals,
};

const lists: AccountLists = {
  account_groups: [
    { account_group_id: "g1", name: "Courant", position: 1, account_count: 3 },
    { account_group_id: "g2", name: "Épargne court terme", position: 2, account_count: 0 },
  ],
  banks: [{ bank_id: "b1", name: "Banque Alpha", account_count: 2 }],
  holders: [{ holder_id: "me", name: "Moi", account_count: 3 }],
};

const empty: AccountsOverview = {
  account_groups: [overview.account_groups[1]],
  overall_total: { real_balance: 0, bank_balance: 0 },
};

// Invented data only, in the order Budgeo created them.
const methods: PaymentMethodSummary[] = [
  { payment_method_id: "m1", name: "Virement", transaction_count: 31 },
  { payment_method_id: "m2", name: "Carte", transaction_count: 12 },
  { payment_method_id: "m3", name: "Dépôt", transaction_count: 0 },
];

/** The lists dialog, open on its tab "Payment methods" (ACV-550). */
async function paymentMethodsTab() {
  await shown();
  press("l", { ctrlKey: true });
  const dialog = await screen.findByRole("dialog", {
    name: "Groupes, banques, titulaires, moyens de paiement",
  });
  for (let tab = 0; tab < 3; tab++) press("ArrowRight");
  await within(dialog).findByRole("tab", { name: "Moyens de paiement", selected: true });
  return dialog;
}

function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

async function shown(data: AccountsOverview = overview) {
  gateway.getAccounts.mockResolvedValue(data);
  renderWithCache(<Window />);
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  // The view's keys are attached by an effect: let React run it before a key is pressed.
  await act(async () => {});
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.prepareFirstStart.mockResolvedValue(null);
  gateway.getAccountLists.mockResolvedValue(lists);
  gateway.getPaymentMethods.mockResolvedValue(methods);
  for (const change of [
    gateway.createAccount,
    gateway.changeAccount,
    gateway.closeAccount,
    gateway.reopenAccount,
    gateway.reorderAccount,
    gateway.createAccountGroup,
    gateway.deleteBank,
  ]) {
    change.mockResolvedValue(null as never);
  }
});

describe("view accounts (ACV, UXC)", () => {
  it("ACV-010: Budgeo starts with the interface's language, then shows the accounts", async () => {
    gateway.getAccounts.mockReturnValue(new Promise(() => {}));
    renderWithCache(<Window />);
    expect(screen.getByText("Chargement…")).toBeInTheDocument();
    await waitFor(() => expect(gateway.prepareFirstStart).toHaveBeenCalledWith("fr"));
  });

  it("#53: a change of the interface's language neither starts again nor listens twice", async () => {
    await shown();
    await act(async () => {
      await i18n.changeLanguage("en");
    });
    await act(async () => {
      await i18n.changeLanguage("fr");
    });
    expect(gateway.prepareFirstStart).toHaveBeenCalledTimes(1);
    expect(changesGateway.onChanges).toHaveBeenCalledTimes(1);
  });

  it("ACV-010, UXC-270: when the accounts cannot be read, Try again reads them again", async () => {
    gateway.getAccounts.mockRejectedValueOnce({ code: "storage_failure" });
    gateway.getAccounts.mockResolvedValueOnce(overview);
    renderWithCache(<Window />);
    fireEvent.click(await screen.findByRole("button", { name: "Réessayer" }));
    expect(await screen.findByText("Compte courant")).toBeInTheDocument();
  });

  it("ACV-260: with no account at all, the view says so", async () => {
    await shown(empty);
    expect(screen.getByText("Aucun compte pour l'instant")).toBeInTheDocument();
  });

  it("ACV-210, ACV-020: closed accounts are hidden; Ctrl+H shows them, marked", async () => {
    await shown();
    expect(screen.queryByText("Ancien compte")).not.toBeInTheDocument();
    press("h", { ctrlKey: true });
    expect(await screen.findByText("Ancien compte")).toBeInTheDocument();
    expect(screen.getByText("Clôturé")).toBeInTheDocument();
  });

  it("UXC-090, UXC-080: the first account is selected; Down selects the next", async () => {
    await shown();
    expect(screen.getByRole("row", { name: /Compte courant/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    press("ArrowDown");
    expect(screen.getByRole("row", { name: /Compte joint/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
  });

  it("ACV-030, ACV-040, ACV-230: Ctrl+N then Ctrl+Enter creates the account", async () => {
    await shown();
    press("ArrowDown");
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    const name = within(dialog).getByRole("textbox", { name: "Nom" });
    expect(name).toHaveFocus();
    fireEvent.change(name, { target: { value: "Livret jeune" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(gateway.createAccount).toHaveBeenCalledWith(
        expect.objectContaining({
          name: "Livret jeune",
          account_group_id: "g1",
          holder_ids: ["me"],
        }),
      ),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("ACV-030, ACV-240: Ctrl+N with no account group opens no dialog and says why", async () => {
    gateway.getAccountLists.mockResolvedValue({ ...lists, account_groups: [] });
    await shown({ account_groups: [], overall_total: totals });
    press("n", { ctrlKey: true });
    expect(await screen.findByText("Créez d'abord un groupe de comptes.")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("ACV-070, UXC-190: a refused value keeps the dialog, its message at the field", async () => {
    gateway.createAccount.mockRejectedValue({ code: "refused", refusals: ["name_taken"] });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Compte joint" },
    });
    press("Enter", { ctrlKey: true });
    const name = await within(dialog).findByRole("textbox", { name: "Nom" });
    await waitFor(() =>
      expect(name).toHaveAccessibleDescription("Un autre compte porte déjà ce nom."),
    );
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("ACC-015-E1, UXC-320-E1: an opening balance of three decimals is refused and no account is created", async () => {
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Compte du tilleul" },
    });
    const balance = within(dialog).getByRole("textbox", { name: "Solde d'ouverture" });
    fireEvent.change(balance, { target: { value: "1250.405" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(balance).toHaveAccessibleDescription("Un montant a au plus deux décimales."),
    );
    expect(gateway.createAccount).not.toHaveBeenCalled();
  });

  it("UXC-190: an unreadable value and a value the core refuses are marked together", async () => {
    gateway.checkAccount.mockRejectedValue({ code: "refused", refusals: ["name_empty"] });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Solde d'ouverture" }), {
      target: { value: "douze" },
    });
    press("Enter", { ctrlKey: true });
    const name = within(dialog).getByRole("textbox", { name: "Nom" });
    await waitFor(() => expect(name).toHaveAccessibleDescription("Saisissez un nom."));
    const balance = within(dialog).getByRole("textbox", { name: "Solde d'ouverture" });
    expect(balance).toHaveAccessibleDescription("Saisissez un montant, par exemple 1250,40.");
    // UXC-190: the focus goes to the first refused field.
    expect(name).toHaveFocus();
    // The unreadable balance is sent as any value; the core saves nothing.
    expect(gateway.checkAccount).toHaveBeenCalledWith(
      null,
      expect.objectContaining({ name: "", opening_balance: 0 }),
    );
    expect(gateway.createAccount).not.toHaveBeenCalled();
  });

  it("ACV-280, ACV-330, UXC-190: the core's refusals are marked together", async () => {
    gateway.createAccount.mockRejectedValue({
      code: "refused",
      refusals: ["name_taken", "account_number_taken"],
    });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    const name = within(dialog).getByRole("textbox", { name: "Nom" });
    fireEvent.change(name, { target: { value: "Compte joint" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(name).toHaveAccessibleDescription("Un autre compte porte déjà ce nom."),
    );
    expect(
      within(dialog).getByRole("textbox", { name: "Numéro de compte" }),
    ).toHaveAccessibleDescription("Un autre compte a déjà ce numéro de compte.");
    expect(name).toHaveFocus();
    expect(gateway.checkAccount).not.toHaveBeenCalled();
  });

  it("UXC-190: an unreadable date is sent as the account's and marked", async () => {
    gateway.checkAccount.mockResolvedValue(null);
    await shown();
    press("F2");
    const dialog = await screen.findByRole("dialog", { name: "Modifier « Compte courant »" });
    const date = within(dialog).getByLabelText("Date d'ouverture");
    fireEvent.change(date, { target: { value: "" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(date).toHaveAccessibleDescription("Saisissez une date valide."));
    expect(gateway.checkAccount).toHaveBeenCalledWith(
      "a1",
      expect.objectContaining({ opening_date: "2026-11-28" }),
    );
    expect(gateway.changeAccount).not.toHaveBeenCalled();
  });

  it("UXC-190: an unreadable value is marked alone when the core refuses nothing else", async () => {
    gateway.checkAccount.mockResolvedValue(null);
    await shown();
    press("F2");
    const dialog = await screen.findByRole("dialog", { name: "Modifier « Compte courant »" });
    const limit = within(dialog).getByRole("textbox", { name: "Découvert autorisé" });
    fireEvent.change(limit, { target: { value: "-x" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(limit).toHaveAccessibleDescription("Saisissez un montant, par exemple 1250,40."),
    );
    expect(gateway.checkAccount).toHaveBeenCalledWith(
      "a1",
      expect.objectContaining({ overdraft_limit: null }),
    );
    expect(within(dialog).getByRole("textbox", { name: "Nom" })).not.toHaveAccessibleDescription();
    expect(gateway.changeAccount).not.toHaveBeenCalled();
  });

  it("UXC-020: Escape closes the account dialog and changes nothing", async () => {
    await shown();
    press("n", { ctrlKey: true });
    await screen.findByRole("dialog");
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.createAccount).not.toHaveBeenCalled();
  });

  it("ACV-050, ACV-060: F2 opens the selected account; Save sends its values", async () => {
    await shown();
    press("F2");
    const dialog = await screen.findByRole("dialog", { name: "Modifier « Compte courant »" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Quotidien" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: /Enregistrer/ }));
    await waitFor(() =>
      expect(gateway.changeAccount).toHaveBeenCalledWith(
        "a1",
        expect.objectContaining({ name: "Quotidien", opening_balance: 10_000_000 }),
      ),
    );
  });

  it("ACV-090, ACV-100: Ctrl+W asks, Enter closes the account", async () => {
    await shown();
    press("w", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Clôturer « Compte courant » ?" });
    expect(dialog).toBeInTheDocument();
    press("Enter");
    await waitFor(() => expect(gateway.closeAccount).toHaveBeenCalledWith("a1"));
  });

  it("ACV-110: Ctrl+W on a closed account reopens it without asking", async () => {
    await shown();
    press("h", { ctrlKey: true });
    await screen.findByText("Ancien compte");
    press("ArrowDown");
    press("ArrowDown");
    press("w", { ctrlKey: true });
    await waitFor(() => expect(gateway.reopenAccount).toHaveBeenCalledWith("a3"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("ACV-120, UXC-120: Alt+Up moves the selected account before the one shown above", async () => {
    await shown();
    press("ArrowDown");
    press("ArrowUp", { altKey: true });
    await waitFor(() => expect(gateway.reorderAccount).toHaveBeenCalledWith("a2", 1));
  });

  it("UXC-085-E3: Down and Up past the accounts in sight scroll the list by one account", async () => {
    await shown();
    const list = document.getElementById("accounts-list-scroller") as HTMLElement;
    layOut(list, 40, 40);
    press("ArrowDown");
    expect(list.scrollTop).toBe(40);
    press("ArrowUp");
    expect(list.scrollTop).toBe(0);
  });

  it("UXC-085-E4: an account moved out of sight by Alt+Down stays in sight", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    await shown();
    const list = document.getElementById("accounts-list-scroller") as HTMLElement;
    layOut(list, 40, 40);
    const [group, other] = overview.account_groups;
    const [first, second, third] = group.accounts;
    gateway.getAccounts.mockResolvedValue({
      ...overview,
      account_groups: [{ ...group, accounts: [second, first, third] }, other],
    });
    press("ArrowDown", { altKey: true });
    await waitFor(() => expect(gateway.reorderAccount).toHaveBeenCalledWith("a1", 2));
    await act(async () =>
      changed({
        changes: [{ domain: "accounts", account_id: "a1", facts: ["accounts_reordered"] }],
        everything: false,
      }),
    );
    await waitFor(() => expect(list.scrollTop).toBe(40));
  });

  it("ACV-130, ACV-150, ACV-160: Ctrl+L, then Ctrl+N and Enter adds an account group", async () => {
    await shown();
    press("l", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", {
      name: "Groupes, banques, titulaires, moyens de paiement",
    });
    press("n", { ctrlKey: true });
    const typed = await within(dialog).findByRole("textbox");
    fireEvent.change(typed, { target: { value: "Projets" } });
    press("Enter");
    await waitFor(() => expect(gateway.createAccountGroup).toHaveBeenCalledWith("Projets"));
  });

  it("ACV-170, ACV-370: Delete on a bank in use says why it stays", async () => {
    gateway.deleteBank.mockRejectedValue({ code: "in_use", account_count: 2 });
    await shown();
    press("l", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", {
      name: "Groupes, banques, titulaires, moyens de paiement",
    });
    press("ArrowRight");
    await within(dialog).findByText("Banque Alpha");
    press("Delete");
    expect(
      await within(dialog).findByText(
        "Impossible de supprimer « Banque Alpha » : 2 comptes l'utilisent, clôturés compris.",
      ),
    ).toBeInTheDocument();
  });

  it("ACV-550, ACV-130: the tab Payment methods lists them by name, each with its transaction count", async () => {
    const dialog = await paymentMethodsTab();
    const items = within(within(dialog).getByRole("list", { name: "Moyens de paiement" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent);
    expect(items.slice(0, 3)).toEqual([
      expect.stringContaining("Carte12 transactions"),
      expect.stringContaining("Dépôt0 transaction"),
      expect.stringContaining("Virement31 transactions"),
    ]);
    expect(within(dialog).queryByRole("button", { name: /déplacer/i })).not.toBeInTheDocument();
  });

  it("ACV-160: Ctrl+N then Enter adds a payment method; F2 renames the selected one", async () => {
    gateway.createPaymentMethod.mockResolvedValue("m4");
    gateway.renamePaymentMethod.mockResolvedValue(null);
    const dialog = await paymentMethodsTab();
    press("n", { ctrlKey: true });
    fireEvent.change(await within(dialog).findByRole("textbox"), {
      target: { value: "Titre restaurant" },
    });
    press("Enter");
    await waitFor(() =>
      expect(gateway.createPaymentMethod).toHaveBeenCalledWith("Titre restaurant"),
    );
    await waitFor(() => expect(within(dialog).queryByRole("textbox")).not.toBeInTheDocument());
    press("F2");
    fireEvent.change(await within(dialog).findByRole("textbox"), { target: { value: "CB" } });
    press("Enter");
    await waitFor(() => expect(gateway.renamePaymentMethod).toHaveBeenCalledWith("m2", "CB"));
  });

  it("ACV-530: a name another payment method has keeps it typed, with its message", async () => {
    gateway.createPaymentMethod.mockRejectedValue({ code: "refused", refusals: ["name_taken"] });
    const dialog = await paymentMethodsTab();
    press("n", { ctrlKey: true });
    fireEvent.change(await within(dialog).findByRole("textbox"), { target: { value: "carte" } });
    press("Enter");
    expect(
      await within(dialog).findByText("Un autre moyen de paiement porte déjà ce nom."),
    ).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox")).toHaveValue("carte");
  });

  it("ACV-170, ACV-540: Delete removes an unused payment method, and says why one in use stays", async () => {
    gateway.deletePaymentMethod.mockImplementation(async (id) => {
      if (id === "m2") throw { code: "has_transactions", transaction_count: 12 };
      return null;
    });
    const dialog = await paymentMethodsTab();
    press("Delete");
    expect(
      await within(dialog).findByText(
        "Impossible de supprimer « Carte » : 12 transactions l'utilisent.",
      ),
    ).toBeInTheDocument();
    press("ArrowDown");
    press("Delete");
    await waitFor(() => expect(gateway.deletePaymentMethod).toHaveBeenCalledWith("m3"));
  });

  it("ACV-550, UXC-270: payment methods that cannot be read say so; Try again reads them again", async () => {
    gateway.getPaymentMethods.mockRejectedValueOnce({ code: "storage_failure" });
    const dialog = await paymentMethodsTab();
    expect(
      await within(dialog).findByText("Impossible de charger ces données."),
    ).toBeInTheDocument();
    press("n", { ctrlKey: true });
    expect(within(dialog).queryByRole("textbox")).not.toBeInTheDocument();
    const retry = within(dialog).getByRole("button", { name: "Réessayer" });
    retry.focus();
    fireEvent.click(retry);
    expect(await within(dialog).findByText("Carte")).toBeInTheDocument();
    // The dialog keeps the focus: its keys still act.
    expect(within(dialog).getByRole("button", { name: "Terminé" })).toHaveFocus();
  });

  it("ACV-380: a tab of the lists dialog with no item says so", async () => {
    gateway.getAccountLists.mockResolvedValue({ account_groups: [], banks: [], holders: [] });
    await shown();
    press("l", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", {
      name: "Groupes, banques, titulaires, moyens de paiement",
    });
    for (const message of [
      "Aucun groupe de comptes pour l'instant.",
      "Aucune banque pour l'instant.",
      "Aucun titulaire pour l'instant.",
    ]) {
      expect(await within(dialog).findByText(message)).toBeInTheDocument();
      press("ArrowRight");
    }
  });

  it("ACV-380: the tab Payment methods with none says so", async () => {
    gateway.getPaymentMethods.mockResolvedValue([]);
    const dialog = await paymentMethodsTab();
    expect(
      await within(dialog).findByText("Aucun moyen de paiement pour l'instant."),
    ).toBeInTheDocument();
  });

  it("ACV-560: a view under 1,050 pixels hides Bank and Holders; its keys act as in list", async () => {
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1_049);
    try {
      await shown();
      expect(screen.queryByRole("columnheader", { name: "Banque" })).not.toBeInTheDocument();
      expect(screen.queryByRole("columnheader", { name: "Titulaires" })).not.toBeInTheDocument();
      expect(screen.getByRole("columnheader", { name: "Type" })).toBeInTheDocument();
      // Each row loses the same two cells: name, type, both balances, menu.
      const row = screen.getByRole("row", { name: /Compte courant/ });
      expect(within(row).getAllByRole("cell")).toHaveLength(5);
      expect(within(row).queryByText("Moi")).not.toBeInTheDocument();
      // ACV-560: closed-shown is drawn as list-narrow too.
      press("h", { ctrlKey: true });
      const closed = await screen.findByRole("row", { name: /Ancien compte/ });
      expect(within(closed).getAllByRole("cell")).toHaveLength(5);
      // ACV-560: every key of list acts as in it.
      press("ArrowDown");
      expect(screen.getByRole("row", { name: /Compte joint/ })).toHaveAttribute(
        "aria-selected",
        "true",
      );
    } finally {
      width.mockRestore();
    }
  });

  it("ACV-560: a view of 1,050 pixels shows every column", async () => {
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1_050);
    try {
      await shown();
      expect(screen.getByRole("columnheader", { name: "Banque" })).toBeInTheDocument();
      expect(screen.getByRole("columnheader", { name: "Titulaires" })).toBeInTheDocument();
    } finally {
      width.mockRestore();
    }
  });

  it("ACV-570: an account's name is cut to its column and shows whole on hover", async () => {
    await shown();
    const name = screen.getByText("Compte courant");
    expect(name).toHaveClass("truncate");
    expect(name).toHaveAttribute("title", "Compte courant");
  });

  it("ADR-002: the view reads again when the core's changes touch the accounts", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    await shown();
    const reads = gateway.getAccounts.mock.calls.length;
    await act(async () =>
      changed({
        changes: [{ domain: "accounts", account_id: "compte-nouveau", facts: ["account_created"] }],
        everything: false,
      }),
    );
    await waitFor(() => expect(gateway.getAccounts.mock.calls.length).toBeGreaterThan(reads));
  });

  it("#83, ACV-030, ACC-200: Ctrl+N with no holder opens the dialog; the account is created without one", async () => {
    gateway.getAccountLists.mockResolvedValue({ ...lists, holders: [] });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Livret jeune" },
    });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(gateway.createAccount).toHaveBeenCalledWith(
        expect.objectContaining({ name: "Livret jeune", holder_ids: [] }),
      ),
    );
  });

  it("UXC-070: Escape answers no to closing; the account stays open", async () => {
    await shown();
    press("w", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Clôturer « Compte courant » ?" });
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.closeAccount).not.toHaveBeenCalled();
  });

  it("ACV-080, UXC-190, UXC-240: a refused change keeps the dialog, focuses the field, clears on edit", async () => {
    gateway.changeAccount.mockRejectedValue({
      code: "refused",
      refusals: ["account_number_taken"],
    });
    await shown();
    press("F2");
    const dialog = await screen.findByRole("dialog", { name: "Modifier « Compte courant »" });
    press("Enter", { ctrlKey: true });
    const number = within(dialog).getByRole("textbox", { name: "Numéro de compte" });
    await waitFor(() => expect(number).toHaveFocus());
    expect(number).toHaveAccessibleDescription("Un autre compte a déjà ce numéro de compte.");
    fireEvent.change(number, { target: { value: "FR76 1" } });
    expect(number).not.toHaveAccessibleDescription();
  });

  it("ACV-220: a new account starts in the selected account's group", async () => {
    const second = structuredClone(overview);
    second.account_groups[1].accounts = [account("a9", "Livret A", "g2", 1)];
    await shown(second);
    press("ArrowDown");
    press("ArrowDown");
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    expect(within(dialog).getByRole("combobox", { name: "Groupe" })).toHaveValue("g2");
  });

  it("ACV-390: the account types are offered in the order of ACC-160", async () => {
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    const types = within(within(dialog).getByRole("combobox", { name: "Type" })).getAllByRole(
      "option",
    );
    expect(types.map((option) => option.textContent)).toEqual([
      "Courant",
      "Épargne",
      "Carte à débit différé",
      "Prêt",
      "Placement",
      "Espèces",
    ]);
  });

  it("UXC-210, UXC-220: typing narrows the holders, Enter adds one, Backspace removes it", async () => {
    gateway.getAccountLists.mockResolvedValue({
      ...lists,
      holders: [...lists.holders, { holder_id: "cam", name: "Camille", account_count: 0 }],
    });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    const add = within(dialog).getByRole("combobox", { name: "Ajouter un titulaire" });
    fireEvent.change(add, { target: { value: "cam" } });
    fireEvent.keyDown(add, { key: "Enter" });
    expect(within(dialog).getByRole("button", { name: "Retirer Camille" })).toBeInTheDocument();
    fireEvent.keyDown(add, { key: "Backspace" });
    expect(within(dialog).queryByRole("button", { name: "Retirer Camille" })).toBeNull();
    expect(gateway.createAccount).not.toHaveBeenCalled();
  });

  it("UXC-070: Enter on Cancel answers no", async () => {
    await shown();
    press("w", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Clôturer « Compte courant » ?" });
    fireEvent.keyDown(within(dialog).getByRole("button", { name: /Annuler/ }), { key: "Enter" });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.closeAccount).not.toHaveBeenCalled();
  });

  it("ACV-150, ACV-160: F2 renames the selected item in place", async () => {
    gateway.renameAccountGroup.mockResolvedValue(null);
    await shown();
    press("l", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", {
      name: "Groupes, banques, titulaires, moyens de paiement",
    });
    press("F2");
    const typed = await within(dialog).findByRole("textbox");
    fireEvent.change(typed, { target: { value: "Quotidien" } });
    press("Enter");
    await waitFor(() => expect(gateway.renameAccountGroup).toHaveBeenCalledWith("g1", "Quotidien"));
  });

  it("ACV-170: Delete removes an item no account uses, without asking", async () => {
    gateway.deleteAccountGroup.mockResolvedValue(null);
    await shown();
    press("l", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Groupes, banques, titulaires, moyens de paiement" });
    press("ArrowDown");
    press("Delete");
    await waitFor(() => expect(gateway.deleteAccountGroup).toHaveBeenCalledWith("g2"));
  });

  it("ACV-200: Escape closes the lists dialog", async () => {
    await shown();
    press("l", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Groupes, banques, titulaires, moyens de paiement" });
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("ACV-500: Enter on an account opens its transactions", async () => {
    await shown();
    press("ArrowDown");
    press("Enter");
    expect(open).toHaveBeenCalledWith("a2");
  });

  it("ACV-500: Enter on a button does what the button does, and opens no account", async () => {
    await shown();
    const lists = screen.getByRole("button", {
      name: "Groupes, banques, titulaires, moyens de paiement",
    });
    lists.focus();
    fireEvent.keyDown(lists, { key: "Enter" });
    expect(open).not.toHaveBeenCalled();
  });

  it("ACV-510, ACV-520: back from an open account's transactions, that account is selected", async () => {
    gateway.getAccounts.mockResolvedValue(overview);
    renderWithCache(<Window cameFrom="a2" />);
    expect(await screen.findByRole("row", { name: /Compte joint/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(screen.queryByText("Ancien compte")).not.toBeInTheDocument();
    expect(
      screen.getByRole("checkbox", { name: "Afficher les comptes clôturés" }),
    ).not.toBeChecked();
  });

  it("ACV-510, ACV-520: back from a closed account's transactions, closed accounts are shown", async () => {
    gateway.getAccounts.mockResolvedValue(overview);
    renderWithCache(<Window cameFrom="a3" />);
    expect(await screen.findByRole("row", { name: /Ancien compte/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(screen.getByRole("checkbox", { name: "Afficher les comptes clôturés" })).toBeChecked();
  });

  it("KSV-030: the keyboard help lists Enter, 'Transactions', among the view's keys", async () => {
    gateway.getAccounts.mockResolvedValue(overview);
    renderWithCache(
      <>
        <Window />
        <KeyboardHelp />
      </>,
    );
    await screen.findByText("Compte courant");
    fireEvent.keyDown(window, { key: "F1" });
    const here = document.getElementById("shell-shortcuts-here");
    expect(here).toHaveTextContent("TransactionsEntrée");
    expect(here?.textContent?.indexOf("Transactions")).toBeGreaterThan(
      here?.textContent?.indexOf("Groupes, banques, titulaires, moyens de paiement") ?? -1,
    );
  });
});
