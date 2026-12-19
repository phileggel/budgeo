import { act, fireEvent, renderHook, screen, waitFor, within } from "@testing-library/react";
import type { CategoryNode, Changes, PayeeSummary } from "../../bindings";
import { changesGateway } from "../../infra/gateway";
import { useChanges } from "../../infra/useChanges";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { Navigation } from "../../shell/Navigation";
import { useNavigation } from "../../shell/useNavigation";
import { layOut, renderWithCache } from "../../test-support";
import { importGateway } from "../import/gateway";
import { ImportEntry } from "../import/ImportEntry";
import { payeesGateway } from "./gateway";
import { PayeesView } from "./PayeesView";

vi.mock("../../infra/gateway", () => ({
  changesGateway: { onChanges: vi.fn(async () => () => {}) },
}));

vi.mock("../import/gateway", () => ({
  importGateway: {
    getImportFolder: vi.fn(),
    chooseImportFolder: vi.fn(),
    importFormerSoftware: vi.fn(),
  },
}));

vi.mock("./gateway", () => ({
  payeesGateway: {
    getPayees: vi.fn(),
    getCategories: vi.fn(),
    createPayee: vi.fn(),
    changePayee: vi.fn(),
    mergePayee: vi.fn(),
    deletePayee: vi.fn(),
  },
}));

const gateway = vi.mocked(payeesGateway);
const onShow = vi.fn();

/** The view as the window holds it: the listener of the core's changes, the shell's keys. */
function Window() {
  useChanges();
  return (
    <>
      <Navigation shown="payees" onShow={onShow} />
      <ImportEntry />
      <KeyboardHelp />
      <PayeesView />
    </>
  );
}

// Invented data only.
function payee(
  id: string,
  name: string,
  category: string | null,
  note: string | null = null,
): PayeeSummary {
  return { payee_id: id, name, default_category_id: category, note, transaction_count: 0 };
}

function node(
  id: string,
  name: string,
  kind: "income" | "expense",
  group: string | null,
  position: number,
  path: string[],
  count = 0,
): CategoryNode {
  return {
    category_id: id,
    name,
    kind,
    category_group_id: group,
    position,
    level: group ? 2 : 1,
    category_count: count,
    path,
  };
}

// As the core sends them: by name ignoring case, so "É" after "G".
const payees: PayeeSummary[] = [
  payee("p1", "Assurance Horizon", "insurance"),
  payee("p2", "Boulangerie Martin", "bread"),
  payee("p4", "Employeur Durand", "salary"),
  payee("p5", "Garage du Pont", null),
  payee("p3", "Électricité du Sud", "energy", "Contrat fictif"),
];

const nodes: CategoryNode[] = [
  node("salary", "Salaires", "income", null, 1, ["Salaires"]),
  node("food", "Alimentation", "expense", null, 1, ["Alimentation"], 1),
  node("bread", "Pain", "expense", "food", 1, ["Alimentation", "Pain"]),
  node("housing", "Logement", "expense", null, 2, ["Logement"], 2),
  node("energy", "Énergie", "expense", "housing", 1, ["Logement", "Énergie"]),
  node("insurance", "Assurance habitation", "expense", "housing", 2, [
    "Logement",
    "Assurance habitation",
  ]),
];

const row = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const search = () => screen.getByRole("searchbox", { name: "Rechercher un tiers" });
const press = (key: string, init: KeyboardEventInit = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });

async function shown(data: PayeeSummary[] = payees) {
  gateway.getPayees.mockResolvedValue(data);
  renderWithCache(<Window />);
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  // The view's keys are attached by an effect: let React run it before a key is pressed.
  await act(async () => {});
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(changesGateway.onChanges).mockImplementation(async () => () => {});
  vi.mocked(importGateway.getImportFolder).mockResolvedValue(null);
  gateway.getCategories.mockResolvedValue(nodes);
  gateway.createPayee.mockResolvedValue("p9");
  gateway.changePayee.mockResolvedValue(null);
  gateway.mergePayee.mockResolvedValue(null);
  gateway.deletePayee.mockResolvedValue(null);
});

describe("view payees (PYV, #19)", () => {
  it("PYV-010, UXC-260: the view reads the payees and the categories, loading meanwhile", async () => {
    gateway.getPayees.mockReturnValue(new Promise(() => {}));
    renderWithCache(<Window />);
    expect(screen.getByRole("heading", { name: "Tiers" })).toBeInTheDocument();
    expect(screen.getByText("Chargement…")).toBeInTheDocument();
    await waitFor(() => expect(gateway.getCategories).toHaveBeenCalled());
    expect(gateway.getPayees).toHaveBeenCalled();
  });

  it("PYV-010, UXC-270: when the payees cannot be read, Try again reads them again", async () => {
    gateway.getPayees.mockRejectedValueOnce({ code: "storage_failure" });
    gateway.getPayees.mockResolvedValueOnce(payees);
    renderWithCache(<Window />);
    expect(await screen.findByText("Impossible de charger ces données.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Réessayer" }));
    expect(await screen.findByText("Garage du Pont")).toBeInTheDocument();
  });

  it("PYV-190: with no payee at all, the view says so", async () => {
    await shown([]);
    expect(
      screen.getByText("Aucun tiers pour l'instant. Créez votre premier tiers."),
    ).toBeVisible();
    expect(screen.getByRole("button", { name: "Nouveau tiers" })).toBeInTheDocument();
  });

  it("UXC-140, UXC-090, PYV-250: by name in French, the first selected, each with its category's path and note, counted", async () => {
    await shown();
    const names = screen.getAllByRole("row").slice(1);
    expect(names.map((r) => within(r).getAllByRole("cell")[0].textContent)).toEqual([
      "Assurance Horizon",
      "Boulangerie Martin",
      "Électricité du Sud",
      "Employeur Durand",
      "Garage du Pont",
    ]);
    expect(row("Assurance Horizon")).toHaveAttribute("aria-selected", "true");
    expect(row("Boulangerie Martin")).toHaveTextContent("Dépenses › Alimentation › Pain");
    expect(row("Employeur Durand")).toHaveTextContent("Revenus › Salaires");
    expect(row("Électricité du Sud")).toHaveTextContent("Contrat fictif");
    expect(row("Garage du Pont")).toHaveTextContent("—");
    expect(screen.getByText("5 tiers")).toBeInTheDocument();
  });

  it("UXC-080: Down selects the next payee shown", async () => {
    await shown();
    press("ArrowDown");
    expect(row("Boulangerie Martin")).toHaveAttribute("aria-selected", "true");
  });

  it("UXC-085-E1, UXC-085-E2: Down past the last payee in sight scrolls the list by one payee, and not before", async () => {
    await shown();
    const list = document.getElementById("payees-list-scroller") as HTMLElement;
    layOut(list, 40, 80);
    press("ArrowDown");
    expect(list.scrollTop).toBe(0);
    press("ArrowDown");
    expect(list.scrollTop).toBe(40);
    press("ArrowUp");
    expect(list.scrollTop).toBe(40);
    press("ArrowUp");
    expect(list.scrollTop).toBe(0);
  });

  it("PYV-020, PYV-040: Ctrl+N then Ctrl+Enter creates the payee, without category or note", async () => {
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    const name = within(dialog).getByRole("textbox", { name: "Nom" });
    expect(name).toHaveFocus();
    expect(within(dialog).getByRole("combobox", { name: "Catégorie par défaut" })).toHaveValue(
      "Aucune",
    );
    fireEvent.change(name, { target: { value: "Librairie des Quais" } });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(gateway.createPayee).toHaveBeenCalledWith({
        name: "Librairie des Quais",
        default_category_id: null,
        note: null,
      }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("PYV-020: the button 'New payee' opens the dialog from the view empty", async () => {
    await shown([]);
    fireEvent.click(screen.getByRole("button", { name: "Nouveau tiers" }));
    expect(await screen.findByRole("dialog", { name: "Nouveau tiers" })).toBeInTheDocument();
  });

  it("PYV-270, UXC-200: the default category offers None then every category with its path; typing narrows them", async () => {
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    const field = within(dialog).getByRole("combobox", { name: "Catégorie par défaut" });
    fireEvent.click(field);
    expect(
      within(dialog)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual([
      "Aucune",
      "Revenus › Salaires",
      "Dépenses › Alimentation",
      "Dépenses › Alimentation › Pain",
      "Dépenses › Logement",
      "Dépenses › Logement › Énergie",
      "Dépenses › Logement › Assurance habitation",
    ]);
    fireEvent.change(field, { target: { value: "logement energ" } });
    expect(within(dialog).queryAllByRole("option")).toHaveLength(0);
    fireEvent.change(field, { target: { value: "LOGEMENT › ENERG" } });
    expect(
      within(dialog)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["Dépenses › Logement › Énergie"]);
    fireEvent.click(within(dialog).getByRole("option", { name: "Dépenses › Logement › Énergie" }));
    expect(field).toHaveValue("Dépenses › Logement › Énergie");
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Régie du Gaz" },
    });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Note" }), {
      target: { value: "Relevé fictif" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Créer" }));
    await waitFor(() =>
      expect(gateway.createPayee).toHaveBeenCalledWith({
        name: "Régie du Gaz",
        default_category_id: "energy",
        note: "Relevé fictif",
      }),
    );
  });

  it("UXC-200: Up and Down choose the category before or after", async () => {
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    const field = within(dialog).getByRole("combobox", { name: "Catégorie par défaut" });
    field.focus();
    press("ArrowDown");
    press("ArrowDown");
    expect(field).toHaveValue("Dépenses › Alimentation");
    press("ArrowUp");
    expect(field).toHaveValue("Revenus › Salaires");
  });

  it("PYV-040, PYV-200, UXC-190: a name taken keeps the dialog, its message at the field", async () => {
    gateway.createPayee.mockRejectedValue({ code: "refused", refusals: ["name_taken"] });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    const name = within(dialog).getByRole("textbox", { name: "Nom" });
    fireEvent.change(name, { target: { value: "Garage du Pont" } });
    press("Enter");
    await waitFor(() => expect(name).toHaveAccessibleDescription("Un tiers porte déjà ce nom."));
    expect(name).toHaveFocus();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("PYV-260: a note too long is refused at the note", async () => {
    gateway.createPayee.mockRejectedValue({ code: "refused", refusals: ["note_too_long"] });
    await shown();
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Librairie" },
    });
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Note" })).toHaveAccessibleDescription(
        "Une note compte au plus 2 000 caractères.",
      ),
    );
  });

  it("PYV-050, UXC-020: Escape closes the dialog and changes nothing", async () => {
    await shown();
    press("n", { ctrlKey: true });
    await screen.findByRole("dialog");
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.createPayee).not.toHaveBeenCalled();
  });

  it("PYV-030, PYV-040: F2 opens 'Change payee' filled with its values; Save sends them", async () => {
    await shown();
    press("ArrowDown");
    press("ArrowDown");
    press("F2");
    const dialog = await screen.findByRole("dialog", { name: "Modifier le tiers" });
    expect(within(dialog).getByRole("textbox", { name: "Nom" })).toHaveValue("Électricité du Sud");
    expect(within(dialog).getByRole("combobox", { name: "Catégorie par défaut" })).toHaveValue(
      "Dépenses › Logement › Énergie",
    );
    expect(within(dialog).getByRole("textbox", { name: "Note" })).toHaveValue("Contrat fictif");
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Électricité du Nord" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Enregistrer" }));
    await waitFor(() =>
      expect(gateway.changePayee).toHaveBeenCalledWith("p3", {
        name: "Électricité du Nord",
        default_category_id: "energy",
        note: "Contrat fictif",
      }),
    );
  });

  it("PYV-030, UXC-430: a double-click on a payee opens 'Change payee'", async () => {
    await shown();
    fireEvent.doubleClick(row("Garage du Pont"));
    const dialog = await screen.findByRole("dialog", { name: "Modifier le tiers" });
    expect(within(dialog).getByRole("textbox", { name: "Nom" })).toHaveValue("Garage du Pont");
  });

  it("PYV-060, PYV-170, PYV-240, PYV-220: Ctrl+M offers every other payee, none chosen; Merge with none says so", async () => {
    await shown();
    press("ArrowDown");
    press("m", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", {
      name: "Fusionner « Boulangerie Martin »",
    });
    const field = within(dialog).getByRole("combobox", { name: "Dans le tiers" });
    expect(field).toHaveFocus();
    expect(field).toHaveValue("");
    fireEvent.click(field);
    expect(
      within(dialog)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["Assurance Horizon", "Électricité du Sud", "Employeur Durand", "Garage du Pont"]);
  });

  it("PYV-220: Merge with no payee chosen says so, and merges nothing", async () => {
    await shown();
    press("m", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog");
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText("Choisissez le tiers dans lequel le fusionner."),
    ).toBeInTheDocument();
    expect(gateway.mergePayee).not.toHaveBeenCalled();
  });

  it("PYV-070, PYV-240: typing narrows the payees; Merge merges into the one chosen", async () => {
    await shown();
    press("ArrowDown");
    press("m", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog");
    const field = within(dialog).getByRole("combobox", { name: "Dans le tiers" });
    fireEvent.change(field, { target: { value: "electr" } });
    expect(
      within(dialog)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["Électricité du Sud"]);
    fireEvent.click(within(dialog).getByRole("option", { name: "Électricité du Sud" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Fusionner" }));
    await waitFor(() => expect(gateway.mergePayee).toHaveBeenCalledWith("p2", "p3"));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("PYV-070, UXC-280: a merge refused keeps the dialog and says the change was not saved", async () => {
    gateway.mergePayee.mockRejectedValue({ code: "not_found" });
    await shown();
    press("m", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByRole("combobox", { name: "Dans le tiers" }), {
      target: { value: "garage" },
    });
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText("La modification n'a pas pu être enregistrée."),
    ).toBeInTheDocument();
    expect(gateway.mergePayee).toHaveBeenCalledWith("p1", "p5");
  });

  it("PYV-080: Escape leaves the merge, nothing merged", async () => {
    await shown();
    press("m", { ctrlKey: true });
    await screen.findByRole("dialog");
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.mergePayee).not.toHaveBeenCalled();
  });

  it("PYV-240, UXC-390: with a single payee, Ctrl+M does nothing and 'Merge into…' cannot be chosen", async () => {
    await shown([payee("p1", "Garage du Pont", null)]);
    press("m", { ctrlKey: true });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.contextMenu(row("Garage du Pont"));
    expect(screen.getByRole("menuitem", { name: /Fusionner dans…/ })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  });

  it("PYV-090: Delete deletes the selected payee without asking", async () => {
    await shown();
    press("ArrowDown");
    press("Delete");
    await waitFor(() => expect(gateway.deletePayee).toHaveBeenCalledWith("p2"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("PYV-090, PYV-210: a payee that transactions have stays, and the view says why", async () => {
    gateway.deletePayee.mockRejectedValue({ code: "has_transactions", transaction_count: 3 });
    await shown();
    press("Delete");
    expect(
      await screen.findByText(
        "Impossible de supprimer « Assurance Horizon » : 3 transactions l'utilisent. Fusionnez-le plutôt dans un autre tiers.",
      ),
    ).toBeInTheDocument();
  });

  it("PYV-100, PYV-110, PYV-180, PYV-250: Ctrl+F goes to the search; typing narrows the payees, accents and capitals aside", async () => {
    await shown();
    press("f", { ctrlKey: true });
    expect(search()).toHaveFocus();
    fireEvent.change(search(), { target: { value: "DU" } });
    expect(screen.getAllByRole("row").slice(1)).toHaveLength(3);
    fireEvent.change(search(), { target: { value: "electricite" } });
    expect(screen.getAllByRole("row").slice(1)).toHaveLength(1);
    expect(row("Électricité du Sud")).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("1 tiers")).toBeInTheDocument();
  });

  it("PYV-230: a search that finds no payee says so", async () => {
    await shown();
    press("f", { ctrlKey: true });
    fireEvent.change(search(), { target: { value: "zzz" } });
    expect(screen.getByText("Aucun tiers ne correspond à « zzz ».")).toBeInTheDocument();
  });

  it("PYV-120: Escape in the search empties it, every payee shown, the selection kept", async () => {
    await shown();
    press("f", { ctrlKey: true });
    fireEvent.change(search(), { target: { value: "garage" } });
    press("Escape");
    expect(search()).toHaveValue("");
    expect(screen.getAllByRole("row").slice(1)).toHaveLength(5);
    expect(row("Garage du Pont")).toHaveAttribute("aria-selected", "true");
  });

  it("PYV-160: the search is empty each time the view is opened", async () => {
    await shown();
    expect(search()).toHaveValue("");
  });

  it("PYV-290: in the search, Down moves the selection, F2 opens the payee, Delete edits the text", async () => {
    await shown();
    press("f", { ctrlKey: true });
    fireEvent.change(search(), { target: { value: "du " } });
    expect(row("Électricité du Sud")).toHaveAttribute("aria-selected", "true");
    press("ArrowDown");
    expect(row("Garage du Pont")).toHaveAttribute("aria-selected", "true");
    press("Delete");
    expect(gateway.deletePayee).not.toHaveBeenCalled();
    press("F2");
    expect(await screen.findByRole("dialog", { name: "Modifier le tiers" })).toBeInTheDocument();
  });

  it("PYV-290, SHV-200, SHV-220: in the search, Ctrl+1 and Ctrl+I keep their meaning", async () => {
    await shown();
    press("f", { ctrlKey: true });
    press("&", { ctrlKey: true, code: "Digit1" });
    expect(onShow).toHaveBeenCalledWith("accounts");
    press("i", { ctrlKey: true });
    expect(
      await screen.findByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" }),
    ).toBeInTheDocument();
  });

  it("PYV-290, SHV-230: in the search, Ctrl+B closes the navigation", async () => {
    localStorage.clear();
    const navigation = renderHook(() => useNavigation(false));
    await shown();
    press("f", { ctrlKey: true });
    press("b", { ctrlKey: true, code: "KeyB" });
    expect(navigation.result.current.open).toBe(false);
  });

  it("PYV-130, PYV-140, PYV-150, UXC-390: a right-click opens the payee's menu; Escape closes it", async () => {
    await shown();
    fireEvent.contextMenu(row("Garage du Pont"));
    expect(row("Garage du Pont")).toHaveAttribute("aria-selected", "true");
    const menu = screen.getByRole("menu", { name: "Garage du Pont" });
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((m) => m.textContent),
    ).toEqual(["ModifierF2", "Fusionner dans…CtrlM", "SupprimerSuppr"]);
    fireEvent.keyDown(menu, { key: "Escape" });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(row("Garage du Pont")).toHaveAttribute("aria-selected", "true");
  });

  it("PYV-140: the menu's entries do what their keys do", async () => {
    await shown();
    fireEvent.click(screen.getAllByRole("button", { name: "Plus d'actions" })[0]);
    fireEvent.click(screen.getByRole("menuitem", { name: /Supprimer/ }));
    await waitFor(() => expect(gateway.deletePayee).toHaveBeenCalledWith("p1"));
    fireEvent.contextMenu(row("Garage du Pont"));
    fireEvent.click(screen.getByRole("menuitem", { name: /Fusionner dans…/ }));
    expect(
      await screen.findByRole("dialog", { name: "Fusionner « Garage du Pont »" }),
    ).toBeInTheDocument();
  });

  it("PYV-280: a payee created that the search would hide empties the search, and is selected", async () => {
    let changed: (changes: Changes) => void = () => {};
    vi.mocked(changesGateway.onChanges).mockImplementation(async (onChanges) => {
      changed = onChanges;
      return () => {};
    });
    await shown();
    press("f", { ctrlKey: true });
    fireEvent.change(search(), { target: { value: "garage" } });
    press("n", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Nouveau tiers" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Nom" }), {
      target: { value: "Librairie des Quais" },
    });
    gateway.getPayees.mockResolvedValue([...payees, payee("p9", "Librairie des Quais", null)]);
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await act(async () =>
      changed({ changes: [{ domain: "payees", facts: ["payee_created"] }], everything: false }),
    );
    await waitFor(() =>
      expect(row("Librairie des Quais")).toHaveAttribute("aria-selected", "true"),
    );
    expect(search()).toHaveValue("");
    expect(screen.getAllByRole("row").slice(1)).toHaveLength(6);
  });

  it("KSV-030: the keyboard help lists the view's keys, in the order of its spec", async () => {
    await shown();
    press("F1");
    const help = screen.getByRole("dialog", { name: "Raccourcis clavier" });
    const here = within(help).getByRole("heading", { name: "Tiers" }).parentElement;
    expect(here).toHaveTextContent(
      "Nouveau tiersCtrlNModifierF2Fusionner dans…CtrlMSupprimerSupprRechercher un tiersCtrlFVider la recherche (dans la recherche)Échap",
    );
  });

  it("KSV-030, UXC-060: over the merge dialog, the help lists its keys and Tab", async () => {
    await shown();
    press("ArrowDown");
    press("m", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Fusionner « Boulangerie Martin »" });
    press("F1");
    const help = await screen.findByRole("dialog", { name: "Raccourcis clavier" });
    expect(within(help).getByText("Fusionner")).toBeVisible();
    expect(within(help).getByText("Champ suivant")).toBeVisible();
  });
});
