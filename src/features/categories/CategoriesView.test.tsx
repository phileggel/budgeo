import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { CategoryNode } from "../../bindings";
import { layOut, renderWithCache } from "../../test-support";
import { CategoriesView } from "./CategoriesView";
import { categoriesGateway } from "./gateway";

vi.mock("./gateway", () => ({
  categoriesGateway: {
    getCategories: vi.fn(),
    createCategory: vi.fn(),
    renameCategory: vi.fn(),
    reorderCategory: vi.fn(),
    moveCategory: vi.fn(),
    deleteCategory: vi.fn(),
  },
}));

const gateway = vi.mocked(categoriesGateway);

// Invented names only.
function node(
  id: string,
  name: string,
  group: string | null,
  position: number,
  level: number,
  count = 0,
): CategoryNode {
  return {
    category_id: id,
    name,
    kind: "expense",
    category_group_id: group,
    position,
    level,
    category_count: count,
    path: [name],
  };
}

const nodes: CategoryNode[] = [
  node("food", "Alimentation", null, 1, 1, 2),
  node("groceries", "Courses", "food", 1, 2),
  node("restaurants", "Restaurants", "food", 2, 2),
  node("housing", "Logement", null, 2, 1),
];

const row = (id: string) => document.getElementById(`categories-row-${id}`) as HTMLElement;
const press = (key: string, init: KeyboardEventInit = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });

async function shown(data: CategoryNode[] = nodes) {
  gateway.getCategories.mockResolvedValue(data);
  renderWithCache(<CategoriesView />);
  await waitFor(() => expect(screen.queryByText("Chargement…")).not.toBeInTheDocument());
  await act(async () => {});
}

beforeEach(() => {
  vi.resetAllMocks();
  for (const write of [
    gateway.renameCategory,
    gateway.reorderCategory,
    gateway.moveCategory,
    gateway.deleteCategory,
  ]) {
    write.mockResolvedValue(null);
  }
  gateway.createCategory.mockResolvedValue("new");
});

describe("view categories (CTV, #18)", () => {
  it("CTV-240, CTV-250: the kinds are unfolded, the category groups folded", async () => {
    await shown();
    expect(row("income")).toBeInTheDocument();
    expect(row("food")).toHaveAttribute("aria-expanded", "false");
    expect(row("groceries")).toBeNull();
  });

  it("CTV-270: with no category at all, the view says so", async () => {
    await shown([]);
    expect(screen.getByText("Aucune catégorie")).toBeInTheDocument();
  });

  it("UXC-085: Down and Up past the rows in sight scroll the tree by one row", async () => {
    await shown();
    const tree = screen.getByRole("tree");
    layOut(tree, 40, 40);
    press("ArrowDown");
    expect(tree.scrollTop).toBe(40);
    press("ArrowUp");
    expect(tree.scrollTop).toBe(0);
  });

  it("CTV-020, CTV-040: Right unfolds a category group, Left folds it", async () => {
    await shown();
    fireEvent.click(row("food"));
    press("ArrowRight");
    expect(row("groceries")).toBeInTheDocument();
    press("ArrowLeft");
    expect(row("groceries")).toBeNull();
  });

  it("CTV-020, CTV-040: a click on a category group's arrow unfolds it, then folds it", async () => {
    await shown();
    const arrow = () => document.getElementById("categories-row-food-toggle") as HTMLElement;
    expect(arrow()).toHaveAccessibleName("Déplier");
    fireEvent.click(arrow());
    expect(row("groceries")).toBeInTheDocument();
    expect(arrow()).toHaveAccessibleName("Replier");
    fireEvent.click(arrow());
    expect(row("groceries")).toBeNull();
  });

  it("CTV-070, CTV-100: Ctrl+N then Enter creates a category beside the selected one", async () => {
    await shown();
    fireEvent.click(row("housing"));
    press("n", { ctrlKey: true });
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Loisirs" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() =>
      expect(gateway.createCategory).toHaveBeenCalledWith("Loisirs", {
        at: "top",
        kind: "expense",
      }),
    );
  });

  it("CTV-080: Ctrl+Shift+N starts a category under the selected one", async () => {
    await shown();
    fireEvent.click(row("housing"));
    press("N", { ctrlKey: true, shiftKey: true });
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Loyer" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() =>
      expect(gateway.createCategory).toHaveBeenCalledWith("Loyer", {
        at: "under",
        category_id: "housing",
      }),
    );
  });

  it("CTV-290: a new category below level 4 is refused at once", async () => {
    await shown([node("deep", "Profond", null, 1, 4)]);
    fireEvent.click(row("deep"));
    press("N", { ctrlKey: true, shiftKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("au plus à quatre niveaux");
  });

  it("CTV-090, CTV-280: F2 renames in place; a name already taken stays typed with its message", async () => {
    gateway.renameCategory.mockRejectedValue({ code: "refused", refusals: ["name_taken"] });
    await shown();
    fireEvent.click(row("housing"));
    press("F2");
    const field = screen.getByRole("textbox", { name: "Nom" });
    fireEvent.change(field, { target: { value: "Alimentation" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Une autre catégorie porte déjà ce nom.",
    );
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveValue("Alimentation");
  });

  it("CTV-110: Alt+Up moves the category before the one beside it", async () => {
    await shown();
    fireEvent.click(row("housing"));
    press("ArrowUp", { altKey: true });
    await waitFor(() => expect(gateway.reorderCategory).toHaveBeenCalledWith("housing", 1));
  });

  it("CTV-120, CTV-130, CTV-330: Ctrl+M offers the other places, not itself; Enter moves it", async () => {
    await shown();
    fireEvent.click(row("food"));
    press("m", { ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: /Déplacer « Alimentation »/ });
    expect(within(dialog).queryByRole("option", { name: "Courses" })).toBeNull();
    expect(within(dialog).queryByRole("option", { name: "Alimentation" })).toBeNull();
    fireEvent.click(within(dialog).getByRole("option", { name: "Logement" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Déplacer" }));
    await waitFor(() =>
      expect(gateway.moveCategory).toHaveBeenCalledWith("food", {
        at: "under",
        category_id: "housing",
      }),
    );
  });

  it("CTV-150, CTV-300: Delete on a category that holds others says why it stays", async () => {
    gateway.deleteCategory.mockRejectedValue({ code: "holds_categories", category_count: 2 });
    await shown();
    fireEvent.click(row("food"));
    press("Delete");
    expect(await screen.findByRole("alert")).toHaveTextContent("elle contient 2 catégories");
  });

  it("CTV-350, CAT-090: Delete on a category transactions are filed under says why it stays", async () => {
    gateway.deleteCategory.mockRejectedValue({ code: "has_transactions", transaction_count: 4 });
    await shown();
    fireEvent.click(row("housing"));
    press("Delete");
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "« Logement » ne peut pas être supprimée : des transactions y sont classées.",
    );
    // CTV-350's state refused: the category stays.
    expect(row("housing")).toBeInTheDocument();
  });

  it("CTV-160, CTV-170: a right-click opens the category's menu; an entry does what its key does", async () => {
    await shown();
    fireEvent.contextMenu(row("housing"));
    fireEvent.click(screen.getByRole("menuitem", { name: /Renommer/ }));
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveValue("Logement");
  });

  it("CTV-320: F2 and Delete do nothing on a kind, and it has no menu", async () => {
    await shown();
    fireEvent.click(row("expense"));
    press("F2");
    press("Delete");
    fireEvent.contextMenu(row("expense"));
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("menu")).toBeNull();
    expect(gateway.deleteCategory).not.toHaveBeenCalled();
  });

  it("CTV-030, CTV-050: Right on an unfolded group selects its first category; Left goes back up", async () => {
    await shown();
    fireEvent.click(row("food"));
    press("ArrowRight");
    press("ArrowRight");
    expect(row("groceries")).toHaveAttribute("aria-selected", "true");
    press("ArrowLeft");
    expect(row("food")).toHaveAttribute("aria-selected", "true");
  });

  it("CTV-060: Expand all unfolds every category group", async () => {
    await shown();
    fireEvent.click(screen.getByRole("button", { name: "Tout déplier" }));
    expect(row("groceries")).toBeInTheDocument();
  });

  it("CTV-140: Escape in the dialog move-to moves nothing", async () => {
    await shown();
    fireEvent.click(row("housing"));
    press("m", { ctrlKey: true });
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(gateway.moveCategory).not.toHaveBeenCalled();
  });

  it("CTV-340, UXC-440: the add row ends the selected category's group and starts a new one", async () => {
    await shown();
    fireEvent.click(row("housing"));
    fireEvent.click(screen.getByRole("button", { name: "Ajouter dans « Dépenses »" }));
    expect(screen.getByRole("textbox", { name: "Nom" })).toHaveValue("");
  });

  it("CTV-210, CTV-220: dropped on another category it moves under it; on one it holds, nothing", async () => {
    await shown();
    fireEvent.click(screen.getByRole("button", { name: "Tout déplier" }));
    const drop = (on: string) => {
      document.elementFromPoint = () => row(on);
    };
    const handle = within(row("food")).getByTitle("Glisser pour déplacer");
    drop("groceries");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { clientX: 900, clientY: 900 });
    fireEvent.pointerUp(window, { clientX: 900, clientY: 900 });
    await act(async () => {});
    expect(gateway.moveCategory).not.toHaveBeenCalled();
    drop("housing");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { clientX: 900, clientY: 900 });
    fireEvent.pointerUp(window, { clientX: 900, clientY: 900 });
    await waitFor(() =>
      expect(gateway.moveCategory).toHaveBeenCalledWith("food", {
        at: "under",
        category_id: "housing",
      }),
    );
  });

  it("CTV-010, UXC-270: when the categories cannot be read, Try again reads them again", async () => {
    gateway.getCategories
      .mockRejectedValueOnce({ code: "storage_failure" })
      .mockResolvedValue(nodes);
    renderWithCache(<CategoriesView />);
    fireEvent.click(await screen.findByRole("button", { name: "Réessayer" }));
    expect(await screen.findByText("Logement")).toBeInTheDocument();
  });

  it("CTV-180: Escape closes the category's menu and changes nothing", async () => {
    await shown();
    fireEvent.contextMenu(row("housing"));
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(row("housing")).toHaveAttribute("aria-selected", "true");
  });

  it("CTV-310: a move to the other kind says a category stays under its kind", async () => {
    gateway.moveCategory.mockRejectedValue({ code: "other_kind" });
    await shown();
    document.elementFromPoint = () => row("income");
    const handle = within(row("housing")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { clientX: 900, clientY: 900 });
    fireEvent.pointerUp(window, { clientX: 900, clientY: 900 });
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Une catégorie reste sous Revenus ou sous Dépenses.",
    );
  });

  it("CTV-210: dropped on the middle of a category beside it, it moves under it", async () => {
    await shown();
    row("food").getBoundingClientRect = () =>
      ({ top: 100, bottom: 130, left: 0, right: 600, height: 30 }) as DOMRect;
    row("housing").getBoundingClientRect = () =>
      ({ top: 130, bottom: 160, left: 0, right: 600, height: 30 }) as DOMRect;
    document.elementFromPoint = () => row("food");
    const handle = within(row("housing")).getByTitle("Glisser pour déplacer");
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 145 });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 115 });
    fireEvent.pointerUp(window, { clientX: 10, clientY: 115 });
    await waitFor(() =>
      expect(gateway.moveCategory).toHaveBeenCalledWith("housing", {
        at: "under",
        category_id: "food",
      }),
    );
    expect(gateway.reorderCategory).not.toHaveBeenCalled();
  });
});
