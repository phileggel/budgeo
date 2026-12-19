import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { AccountLists, AccountOverview, AccountsOverview } from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { AccountsView } from "./AccountsView";
import { accountsGateway } from "./gateway";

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
const open = vi.fn();

// Invented data only.
function account(id: string, name: string, position: number): AccountOverview {
  return {
    account_id: id,
    name,
    account_group_id: "g1",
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
  };
}

const totals = { real_balance: 30_000_000, bank_balance: 30_000_000 };

const overview: AccountsOverview = {
  account_groups: [
    {
      account_group_id: "g1",
      name: "Courant",
      position: 1,
      account_group_total: totals,
      accounts: [
        account("a1", "Compte courant", 1),
        account("a2", "Compte joint", 2),
        account("a3", "Compte épargne", 3),
      ],
    },
  ],
  overall_total: totals,
};

const lists: AccountLists = {
  account_groups: [
    { account_group_id: "g1", name: "Courant", position: 1, account_count: 3 },
    { account_group_id: "g2", name: "Épargne", position: 2, account_count: 0 },
    { account_group_id: "g3", name: "Placements", position: 3, account_count: 0 },
  ],
  banks: [],
  holders: [{ holder_id: "me", name: "Moi", account_count: 3 }],
};

async function shown() {
  gateway.getAccounts.mockResolvedValue(overview);
  renderWithCache(<AccountsView onOpen={open} />);
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  await act(async () => {});
}

const row = (id: string) => document.getElementById(`accounts-row-${id}`) as HTMLElement;

/** Gives each row a place on the page, 30 px high, in document order. */
function layout(selector: string) {
  document.querySelectorAll<HTMLElement>(selector).forEach((element, index) => {
    element.getBoundingClientRect = () =>
      ({ top: 100 + index * 30, bottom: 130 + index * 30, left: 0, right: 600 }) as DOMRect;
  });
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.prepareFirstStart.mockResolvedValue(null);
  gateway.getAccountLists.mockResolvedValue(lists);
  gateway.getPaymentMethods.mockResolvedValue([]);
  gateway.reorderAccount.mockResolvedValue(null);
  gateway.reorderAccountGroup.mockResolvedValue(null);
  gateway.createAccountGroup.mockResolvedValue("g4");
  gateway.renameAccountGroup.mockResolvedValue(null);
  gateway.deleteAccountGroup.mockResolvedValue(null);
});

describe("view accounts with the mouse (#70)", () => {
  it("UXC-360: a click on an account selects it", async () => {
    await shown();
    fireEvent.click(row("a2"));
    expect(row("a2")).toHaveAttribute("aria-selected", "true");
  });

  it("ACV-400, UXC-380, UXC-390: a right-click opens the account's menu, each entry with its key", async () => {
    await shown();
    fireEvent.contextMenu(row("a1"));
    const menu = screen.getByRole("menu");
    expect(row("a1")).toHaveAttribute("aria-selected", "true");
    expect(within(menu).getByRole("menuitem", { name: /Modifier…/ })).toHaveTextContent("F2");
    // UXC-390: the first account cannot move up; the entry is shown and cannot be chosen.
    expect(within(menu).getByRole("menuitem", { name: /Monter/ })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
    expect(within(menu).getByRole("menuitem", { name: /Clôturer…/ })).toHaveTextContent("CtrlW");
  });

  it("ACV-400: the '…' mark opens the same menu", async () => {
    await shown();
    fireEvent.click(document.getElementById("accounts-row-a2-more") as HTMLElement);
    expect(screen.getByRole("menu")).toBeInTheDocument();
    expect(row("a2")).toHaveAttribute("aria-selected", "true");
  });

  it("ACV-410, UXC-400: an entry does what its key does", async () => {
    await shown();
    fireEvent.contextMenu(row("a2"));
    fireEvent.click(screen.getByRole("menuitem", { name: /Descendre/ }));
    await waitFor(() => expect(gateway.reorderAccount).toHaveBeenCalledWith("a2", 3));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("UXC-410: in the menu, Down highlights the next entry and Enter chooses it; no other key acts", async () => {
    await shown();
    fireEvent.contextMenu(row("a2"));
    const menu = screen.getByRole("menu");
    fireEvent.keyDown(menu, { key: "n", ctrlKey: true });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    fireEvent.keyDown(menu, { key: "Enter" });
    await waitFor(() => expect(gateway.reorderAccount).toHaveBeenCalledWith("a2", 1));
  });

  it("ACV-410, ACV-500: the menu's first entry, 'Transactions' with Enter, opens the account", async () => {
    await shown();
    fireEvent.contextMenu(row("a2"));
    const entries = within(screen.getByRole("menu")).getAllByRole("menuitem");
    expect(entries[0]).toHaveTextContent("TransactionsEntrée");
    // UXC-410: the menu opens with it highlighted; Enter chooses it.
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    expect(open).toHaveBeenCalledWith("a2");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    open.mockClear();
    fireEvent.contextMenu(row("a1"));
    fireEvent.click(screen.getByRole("menuitem", { name: /Transactions/ }));
    expect(open).toHaveBeenCalledWith("a1");
  });

  it("ACV-420, UXC-420: Escape, or a click outside, closes the menu and does nothing else", async () => {
    await shown();
    fireEvent.contextMenu(row("a2"));
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    fireEvent.contextMenu(row("a2"));
    fireEvent.pointerDown(row("a3"), { button: 0 });
    fireEvent.click(row("a3"));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(row("a2")).toHaveAttribute("aria-selected", "true");
  });

  it("UXC-430: a double-click on an account opens its change dialog, as F2 does", async () => {
    await shown();
    fireEvent.doubleClick(row("a2"));
    expect(screen.getByRole("dialog", { name: /Compte joint/ })).toBeInTheDocument();
  });

  it("ACV-430, ACV-440, UXC-460: an account dragged by its handle and dropped first takes position 1", async () => {
    await shown();
    layout("[data-drag-group]");
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 105 });
    expect(row("a3")).toHaveClass("opacity-40");
    expect(document.getElementById("accounts-drop-line")).toBeInTheDocument();
    fireEvent.pointerUp(window, { clientX: 10, clientY: 105 });
    await waitFor(() => expect(gateway.reorderAccount).toHaveBeenCalledWith("a3", 1));
    expect(row("a3")).toHaveAttribute("aria-selected", "true");
  });

  it("ACV-450, UXC-470: Escape during a drag, or a drop outside its group, changes nothing", async () => {
    await shown();
    layout("[data-drag-group]");
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 105 });
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 900 });
    await act(async () => {});
    expect(gateway.reorderAccount).not.toHaveBeenCalled();
  });

  it("SHV-280: during a drag, Ctrl+B reaches no shell key", async () => {
    await shown();
    layout("[data-drag-group]");
    const shell = vi.fn();
    window.addEventListener("keydown", shell);
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 105 });
    fireEvent.keyDown(document.body, { key: "b", code: "KeyB", ctrlKey: true });
    expect(shell).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "Escape" });
    window.removeEventListener("keydown", shell);
  });

  it("UXC-510: the view shows no row of key hints", async () => {
    await shown();
    expect(document.querySelector("kbd")).toBeNull();
    expect(screen.getByRole("button", { name: "Nouveau compte" })).toBeInTheDocument();
  });

  it("UXC-440, UXC-390: in the lists dialog, the add row starts a new item; the menu renames and deletes", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Ajouter un groupe" }));
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveValue("");
    // UXC-500: the "✕" drops the name typed in place.
    fireEvent.click(screen.getByRole("button", { name: "Abandonner" }));
    expect(screen.queryByRole("textbox", { name: "Nom" })).not.toBeInTheDocument();
    const second = document.getElementById("accounts-lists-item-g2") as HTMLElement;
    fireEvent.contextMenu(second);
    fireEvent.click(screen.getByRole("menuitem", { name: /Supprimer/ }));
    await waitFor(() => expect(gateway.deleteAccountGroup).toHaveBeenCalledWith("g2"));
  });

  it("ACV-470, UXC-390: on the first group, 'Move up' is shown and cannot be chosen", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.contextMenu(document.getElementById("accounts-lists-item-g1") as HTMLElement);
    const up = screen.getByRole("menuitem", { name: /Monter/ });
    expect(up).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(up);
    expect(gateway.reorderAccountGroup).not.toHaveBeenCalled();
  });

  it("UXC-430, UXC-480: a double-click renames in place; a click outside keeps the name, as Enter does", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.doubleClick(document.getElementById("accounts-lists-item-g2") as HTMLElement);
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Épargne de précaution" } });
    fireEvent.blur(field);
    await waitFor(() =>
      expect(gateway.renameAccountGroup).toHaveBeenCalledWith("g2", "Épargne de précaution"),
    );
  });

  it("ACV-490: an account group dropped above another takes its place", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    layout("#accounts-lists-items [data-drag-group]");
    const third = document.getElementById("accounts-lists-item-g3") as HTMLElement;
    fireEvent.pointerDown(within(third).getByTitle("Glisser pour déplacer"), {
      button: 0,
      clientX: 10,
      clientY: 175,
    });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 125 });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 125 });
    await waitFor(() => expect(gateway.reorderAccountGroup).toHaveBeenCalledWith("g3", 2));
  });

  it("UXC-510: the lists dialog shows no key hint, not even in 'Done'", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    expect(screen.getByRole("button", { name: "Terminé" })).toBeInTheDocument();
    expect(screen.getByRole("dialog").querySelector("kbd")).toBeNull();
  });

  it("UXC-480: while a name is typed in place, a click on 'Done' keeps it, and does nothing else", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.doubleClick(document.getElementById("accounts-lists-item-g2") as HTMLElement);
    fireEvent.change(screen.getByRole("textbox", { name: "Nom" }), {
      target: { value: "Épargne de précaution" },
    });
    const done = screen.getByRole("button", { name: "Terminé" });
    fireEvent.mouseDown(done);
    fireEvent.click(done);
    await waitFor(() =>
      expect(gateway.renameAccountGroup).toHaveBeenCalledWith("g2", "Épargne de précaution"),
    );
    expect(
      screen.getByRole("dialog", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    ).toBeInTheDocument();
  });

  it("UXC-450: a press on a handle that does not move is no drag", async () => {
    await shown();
    layout("[data-drag-group]");
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    expect(row("a3")).not.toHaveClass("opacity-40");
    fireEvent.pointerUp(window, { clientX: 10, clientY: 176 });
    await act(async () => {});
    expect(gateway.reorderAccount).not.toHaveBeenCalled();
  });

  it("UXC-370: the '…' mark shows on the selected account, and on the one under the pointer only", async () => {
    await shown();
    expect(document.getElementById("accounts-row-a1-more")).not.toHaveClass("invisible");
    expect(document.getElementById("accounts-row-a2-more")).toHaveClass("invisible");
    expect(document.getElementById("accounts-row-a2-more")).toHaveClass("group-hover:visible");
  });

  it("UXC-420: with a menu open, a press on another account's handle closes it and moves nothing", async () => {
    await shown();
    fireEvent.contextMenu(row("a1"));
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 175 });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 175 });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(row("a1")).toHaveAttribute("aria-selected", "true");
  });

  it("UXC-460: dropped where it is shown already, closed accounts hidden, it changes nothing", async () => {
    gateway.getAccounts.mockResolvedValue({
      ...overview,
      account_groups: [
        {
          ...overview.account_groups[0],
          accounts: [
            account("a1", "Compte courant", 1),
            { ...account("a2", "Compte joint", 2), account_state: "closed" },
            account("a3", "Compte épargne", 3),
          ],
        },
      ],
    });
    renderWithCache(<AccountsView onOpen={open} />);
    await waitFor(() => expect(row("a3")).toBeInTheDocument());
    layout("[data-drag-group]");
    const handle = within(row("a3")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 145 });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 140 });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 140 });
    await act(async () => {});
    expect(gateway.reorderAccount).not.toHaveBeenCalled();
  });

  it("ACV-190: in 'lists-refused', a click on an item selects it and the message goes", async () => {
    gateway.deleteAccountGroup.mockRejectedValue({ code: "in_use", account_count: 3 });
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Delete" });
    await screen.findByRole("alert");
    fireEvent.click(document.getElementById("accounts-lists-item-g2") as HTMLElement);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(document.getElementById("accounts-lists-item-g2")).toHaveAttribute(
      "aria-current",
      "true",
    );
  });

  it("ACV-480: the lists dialog's menu closed with Escape leaves the dialog as it was", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.contextMenu(document.getElementById("accounts-lists-item-g2") as HTMLElement);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(
      screen.getByRole("dialog", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    ).toBeInTheDocument();
  });

  it("UXC-160: Tab neither keeps nor drops a name typed in place", async () => {
    await shown();
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Ajouter un groupe" }));
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Retraite" } });
    fireEvent.keyDown(field, { key: "Tab" });
    expect(field).toBeInTheDocument();
    expect(gateway.createAccountGroup).not.toHaveBeenCalled();
  });

  it("UXC-490: a click on a holder in the choices adds it", async () => {
    await shown();
    fireEvent.click(screen.getByRole("button", { name: "Nouveau compte" }));
    const dialog = await screen.findByRole("dialog", { name: "Nouveau compte" });
    // The only holder is there from the start (ACV-230): remove it, then add it back by a click.
    fireEvent.click(within(dialog).getByRole("button", { name: "Retirer Moi" }));
    const add = within(dialog).getByRole("combobox", { name: "Ajouter un titulaire" });
    fireEvent.change(add, { target: { value: "Mo" } });
    fireEvent.click(within(dialog).getByRole("option", { name: "Moi" }));
    expect(within(dialog).getByRole("button", { name: "Retirer Moi" })).toBeInTheDocument();
    expect(add).toHaveValue("");
  });

  it("UXC-530: F1 does nothing while a menu is open, and keeps a name typed in place", async () => {
    gateway.getAccounts.mockResolvedValue(overview);
    renderWithCache(
      <>
        <AccountsView onOpen={open} />
        <KeyboardHelp />
      </>,
    );
    await waitFor(() => expect(row("a1")).toBeInTheDocument());
    await act(async () => {});
    fireEvent.contextMenu(row("a1"));
    fireEvent.keyDown(screen.getByRole("menu"), { key: "F1" });
    expect(screen.queryByRole("dialog", { name: "Raccourcis clavier" })).not.toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    fireEvent.click(
      screen.getByRole("button", { name: "Groupes, banques, titulaires, moyens de paiement" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Ajouter un groupe" }));
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Retraite" } });
    fireEvent.keyDown(field, { key: "F1" });
    const help = screen.getByRole("dialog", { name: "Raccourcis clavier" });
    expect(
      within(help).getByRole("heading", {
        name: "Groupes, banques, titulaires, moyens de paiement",
      }),
    ).toBeInTheDocument();
    fireEvent.click(within(help).getByRole("button", { name: "Terminé" }));
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveValue("Retraite");
    expect(gateway.createAccountGroup).not.toHaveBeenCalled();
  });

  it("KSV-040: the keyboard help leaves the view's message as it was", async () => {
    gateway.getAccountLists.mockResolvedValue({ ...lists, account_groups: [] });
    gateway.getAccounts.mockResolvedValue(overview);
    renderWithCache(
      <>
        <AccountsView onOpen={open} />
        <KeyboardHelp />
      </>,
    );
    await waitFor(() => expect(row("a1")).toBeInTheDocument());
    await act(async () => {});
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Créez d'abord un groupe de comptes.");
    fireEvent.keyDown(window, { key: "F1" });
    fireEvent.click(screen.getByRole("button", { name: "Terminé" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Créez d'abord un groupe de comptes.");
  });
});
