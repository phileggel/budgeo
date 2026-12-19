import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ImportProgress, ImportResult, ReplaceOffer } from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { Dialog } from "../../ui/Dialog";
import { importGateway } from "./gateway";
import { ImportEntry } from "./ImportEntry";

vi.mock("./gateway", () => ({
  importGateway: {
    getImportFolder: vi.fn(),
    chooseImportFolder: vi.fn(),
    getReplaceOffers: vi.fn(),
    importFormerSoftware: vi.fn(),
  },
}));

const gateway = vi.mocked(importGateway);

/** A promise the test settles when it chooses. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

const folder = "C:\\Exports exemple";
const result: ImportResult = {
  created_open: 2,
  created_to_sort: 1,
  already_there: 0,
  account_groups_created: 1,
  categories_created: 5,
  categories_already_there: 1,
  payees_created: 30,
  payees_created_with_default_category: 12,
  payees_already_there: 1,
  transactions_imported: 1,
  accounts_with_imported_transactions: 1,
  accounts_with_transactions_already_there: 0,
  accounts_with_transactions_replaced: 0,
  transfers_linked: 0,
  transactions_with_no_other_side: 0,
  not_linked: [],
  refused: [
    { what: "Abîmé", at: null, reason: { code: "unreadable", line: 12 } },
    { what: "Cinquième niveau", at: null, reason: { code: "too_deep" } },
    { what: "Livret", at: null, reason: { code: "account_group_refused" } },
    { what: "Maison", at: null, reason: { code: "category_name_repeated" } },
    { what: "Loyer", at: null, reason: { code: "category_group_refused" } },
    { what: "BOULANGERIE", at: null, reason: { code: "payee_name_repeated" } },
    { what: "Bavard", at: null, reason: { code: "note_too_long" } },
  ],
};

function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

async function opened() {
  renderWithCache(<ImportEntry />);
  press("i", { ctrlKey: true });
  return screen.findByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" });
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.getImportFolder.mockResolvedValue(null);
  gateway.getReplaceOffers.mockResolvedValue([]);
});

describe("the dialog import", () => {
  it("SHV-220, IMV-010: Ctrl+I, or a click on Import…, opens the dialog with no folder", async () => {
    renderWithCache(<ImportEntry />);
    fireEvent.click(screen.getByRole("button", { name: "Importer…" }));
    const dialog = await screen.findByRole("dialog", {
      name: "Importer depuis MS Comptes Bancaires",
    });
    expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue("");
  });

  it("IMV-070: the folder of the last import since Budgeo started fills the field", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
  });

  it("IMV-020: Browse… fills the field with the folder chosen", async () => {
    gateway.chooseImportFolder.mockResolvedValue(folder);
    const dialog = await opened();
    fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
  });

  it("IMV-120: Import with no folder says to choose one", async () => {
    const dialog = await opened();
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText("Choisissez le dossier des exports.")).toBeVisible();
    expect(gateway.importFormerSoftware).not.toHaveBeenCalled();
  });

  /** The dialog once it has imported, with this result. */
  async function imported(done: ImportResult) {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockResolvedValue(done);
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    await within(dialog).findByRole("button", { name: "Terminé" });
    return dialog;
  }

  it("IMV-100-E1: the result counts the transactions imported and the accounts they went in", async () => {
    const dialog = await imported({
      ...result,
      transactions_imported: 12_480,
      accounts_with_imported_transactions: 13,
    });
    expect(
      within(dialog).getByText(/^12\s480 transactions importées dans 13 comptes\.$/),
    ).toBeVisible();
  });

  it("IMV-100: a single transaction in a single account is said in the singular", async () => {
    const dialog = await imported(result);
    expect(within(dialog).getByText("1 transaction importée dans 1 compte.")).toBeVisible();
  });

  it("IMV-170-E1: an account that already has its transactions is said so", async () => {
    const dialog = await imported({ ...result, accounts_with_transactions_already_there: 1 });
    expect(
      within(dialog).getByText("1 compte a déjà ses transactions : laissé tel quel."),
    ).toBeVisible();
  });

  it("IMV-170: several accounts that already have their transactions are said in the plural", async () => {
    const dialog = await imported({ ...result, accounts_with_transactions_already_there: 4 });
    expect(
      within(dialog).getByText("4 comptes ont déjà leurs transactions : laissés tels quels."),
    ).toBeVisible();
  });

  it("IMV-170-E2: with no account that already has its transactions, no line says so", async () => {
    const dialog = await imported(result);
    expect(within(dialog).queryByText(/déjà (ses|leurs) transactions/)).toBeNull();
  });

  it("IMV-260-E1: the result counts the accounts replaced and those left, in place of IMV-170", async () => {
    const dialog = await imported({
      ...result,
      accounts_with_transactions_already_there: 1,
      accounts_with_transactions_replaced: 1,
    });
    expect(
      within(dialog).getByText(
        "2 comptes avaient déjà leurs transactions : 1 remplacé, 1 laissé tel quel.",
      ),
    ).toBeVisible();
    expect(within(dialog).queryByText(/ont déjà leurs transactions/)).toBeNull();
  });

  it("IMV-260: one account replaced is said in the singular", async () => {
    const dialog = await imported({ ...result, accounts_with_transactions_replaced: 1 });
    expect(
      within(dialog).getByText(
        "1 compte avait déjà ses transactions : 1 remplacé, 0 laissé tel quel.",
      ),
    ).toBeVisible();
  });

  it("IMV-180-E1: the transfers linked are counted", async () => {
    const dialog = await imported({ ...result, transfers_linked: 1_840 });
    expect(within(dialog).getByText(/^1\s840 virements liés entre deux comptes\.$/)).toBeVisible();
  });

  it("IMV-180-E2: with no move between two accounts, no line speaks of transfers", async () => {
    const dialog = await imported(result);
    expect(within(dialog).queryByText(/virement/)).toBeNull();
  });

  it("IMV-190-E1: the transfers with no other side are counted", async () => {
    const dialog = await imported({ ...result, transactions_with_no_other_side: 35 });
    expect(
      within(dialog).getByText(
        "35 virements n'ont pas de contrepartie dans les comptes importés : laissés en transactions simples.",
      ),
    ).toBeVisible();
  });

  it("IMV-200-E1: each transfer not linked shows its account, date, amount and candidates, by account then date", async () => {
    const dialog = await imported({
      ...result,
      not_linked: [
        {
          account_name: "Livret",
          transaction_date: "2026-03-05",
          amount: 50_000_000,
          candidates: 1,
        },
        {
          account_name: "Courant",
          transaction_date: "2026-03-05",
          amount: -50_000_000,
          candidates: 2,
        },
        {
          account_name: "Compte joint",
          transaction_date: "2026-03-05",
          amount: 50_000_000,
          candidates: 1,
        },
      ],
    });
    expect(
      within(dialog).getByText("3 virements non liés : laissés en transactions simples"),
    ).toBeVisible();
    const items = within(dialog).getAllByRole("listitem");
    const first = items[0];
    expect(first).toHaveAttribute("id", "import-not-linked-0");
    expect(first).toHaveTextContent("Compte joint");
    const current = items[1];
    expect(current).toHaveTextContent("Courant");
    expect(current).toHaveTextContent("05/03/2026");
    expect(current.textContent?.replace(/\s/g, " ")).toContain("−500,00 €");
    expect(current).toHaveTextContent("2 transactions pourraient être sa contrepartie.");
    expect(items[2]).toHaveTextContent("1 transaction pourrait être sa contrepartie.");
  });

  it("IMV-200: the transfers not linked of one account come by transaction date", async () => {
    const one = { account_name: "Courant", amount: -5_000_000, candidates: 2 };
    const dialog = await imported({
      ...result,
      not_linked: [
        { ...one, transaction_date: "2026-03-05" },
        { ...one, transaction_date: "2025-11-20" },
      ],
    });
    const items = within(dialog).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("20/11/2025");
    expect(items[1]).toHaveTextContent("05/03/2026");
  });

  it("IMV-110-E1: an export refused for a transaction names that transaction's line", async () => {
    const dialog = await imported({
      ...result,
      refused: [{ what: "Courant", at: null, reason: { code: "invalid_transaction", line: 42 } }],
    });
    expect(within(dialog).getByText("1 refusé")).toBeVisible();
    expect(within(dialog).getByText("Courant")).toBeVisible();
    expect(
      within(dialog).getByText("La transaction de la ligne 42 ne peut pas être importée."),
    ).toBeVisible();
  });

  it("IMV-160: a category or payee refused with an empty name is shown by its line", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockResolvedValue({
      ...result,
      refused: [
        { what: "", at: { file: "category_report", line: 14 }, reason: { code: "name_empty" } },
        { what: " ", at: { file: "payee_export", line: 203 }, reason: { code: "name_empty" } },
      ],
    });
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    expect(await within(dialog).findByText("Rapport des catégories, ligne 14")).toBeVisible();
    expect(within(dialog).getByText("Export des tiers, ligne 203")).toBeVisible();
    expect(within(dialog).getAllByText("Le nom est vide.")).toHaveLength(2);
  });

  it("IMV-030, IMV-080, IMV-100, IMV-110, IMV-130: it imports, shows its progress, then the result", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    const running = deferred<ImportResult>();
    let report: (progress: ImportProgress) => void = () => {};
    gateway.importFormerSoftware.mockImplementation((_language, _replaced, onProgress) => {
      report = onProgress;
      return running.promise;
    });
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    await waitFor(() =>
      expect(gateway.importFormerSoftware).toHaveBeenCalledWith("fr", [], expect.any(Function)),
    );
    act(() => report({ done: 1, count: 3 }));
    expect(
      await within(dialog).findByText("Import en cours… 1 export de compte sur 3."),
    ).toBeVisible();
    press("Escape");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await act(async () => running.resolve(result));
    expect(
      await within(dialog).findByText(
        "2 comptes importés, 1 groupe de comptes créé, 1 compte mis dans À classer et clôturé, 0 déjà présent.",
      ),
    ).toBeVisible();
    expect(within(dialog).getByText("5 catégories importées, 1 déjà présente.")).toBeVisible();
    expect(
      within(dialog).getByText(
        "30 tiers importés, 12 avec une catégorie par défaut, 1 déjà présent.",
      ),
    ).toBeVisible();
    expect(within(dialog).getByText("7 refusés")).toBeVisible();
    expect(within(dialog).getByText("Illisible à la ligne 12.")).toBeVisible();
    expect(
      within(dialog).getByText("Une catégorie est au plus à quatre niveaux de profondeur."),
    ).toBeVisible();
    for (const text of [
      "Son groupe de comptes a été refusé.",
      "Une autre catégorie de la liste porte ce nom.",
      "La catégorie qui la contient a été refusée.",
      "Un autre tiers de l'export porte ce nom.",
      "La note dépasse 2 000 caractères.",
    ]) {
      expect(within(dialog).getByText(text)).toBeVisible();
    }
    fireEvent.click(within(dialog).getByRole("button", { name: "Terminé" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("IMV-090: a folder the import refuses keeps the dialog, its reason under the field", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockRejectedValue({ code: "no_account_group_report" });
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText("Ce dossier ne contient pas l'état des soldes par classeur."),
    ).toBeVisible();
  });

  it("IMV-040: Escape leaves the dialog and imports nothing", async () => {
    await opened();
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.importFormerSoftware).not.toHaveBeenCalled();
  });
});

describe("the dialog import, its other paths", () => {
  it("IMV-020: no folder chosen leaves the dialog as it was; a folder chosen after a refusal clears it", async () => {
    gateway.chooseImportFolder.mockResolvedValueOnce(null).mockResolvedValueOnce(folder);
    const dialog = await opened();
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText("Choisissez le dossier des exports.")).toBeVisible();
    fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
    await waitFor(() => expect(gateway.chooseImportFolder).toHaveBeenCalledTimes(1));
    expect(within(dialog).getByText("Choisissez le dossier des exports.")).toBeVisible();
    fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
    await waitFor(() =>
      expect(within(dialog).queryByText("Choisissez le dossier des exports.")).toBeNull(),
    );
  });

  it.each([
    ["folder_unreadable", "Ce dossier ne peut pas être lu."],
    ["no_account_export", "Ce dossier ne contient aucun export de compte."],
    [
      "several_account_group_reports",
      "Ce dossier contient plusieurs états des soldes par classeur.",
    ],
    ["account_group_report_unreadable", "L'état des soldes par classeur ne peut pas être lu."],
    ["no_category_report", "Ce dossier ne contient pas la liste des rubriques."],
    ["several_category_reports", "Ce dossier contient plusieurs listes des rubriques."],
    ["category_report_unreadable", "La liste des rubriques ne peut pas être lue."],
    ["no_payee_export", "Ce dossier ne contient pas l'export des tiers."],
    ["several_payee_exports", "Ce dossier contient plusieurs exports des tiers."],
    ["payee_export_unreadable", "L'export des tiers ne peut pas être lu."],
    ["not_a_payee_export", "Ce n'est pas un export des tiers."],
  ] as const)("IMV-090: %s says why under the field", async (code, text) => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockRejectedValue({ code });
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText(text)).toBeVisible();
  });

  it("IMV-050, IMV-150: an import that cannot finish says nothing was imported", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockRejectedValue({ code: "storage_failure" });
    const dialog = await opened();
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText(
        "L'import n'a pas pu aboutir. Rien n'a été importé : réessayez.",
      ),
    ).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Importer" })).toBeVisible();
  });

  it("IMV-060: Enter, or Escape, in done leaves the dialog", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockResolvedValue(result);
    for (const key of ["Enter", "Escape"]) {
      const { unmount } = renderWithCache(<ImportEntry />);
      press("i", { ctrlKey: true });
      const dialog = await screen.findByRole("dialog");
      await waitFor(() =>
        expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
          folder,
        ),
      );
      press("Enter", { ctrlKey: true });
      await within(dialog).findByRole("button", { name: "Terminé" });
      press(key);
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
      unmount();
    }
  });

  it("IMV-140: while it imports, Ctrl+Enter does nothing and F1 still opens the help", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    gateway.importFormerSoftware.mockReturnValue(new Promise(() => {}));
    renderWithCache(
      <>
        <ImportEntry />
        <KeyboardHelp />
      </>,
    );
    press("i", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog");
    await waitFor(() =>
      expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
        folder,
      ),
    );
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(gateway.importFormerSoftware).toHaveBeenCalledTimes(1));
    press("Enter", { ctrlKey: true });
    expect(gateway.importFormerSoftware).toHaveBeenCalledTimes(1);
    press("F1");
    expect(await screen.findByRole("dialog", { name: "Raccourcis clavier" })).toBeVisible();
  });

  it("SHV-220: while another dialog is open, Ctrl+I does nothing", async () => {
    renderWithCache(
      <>
        <ImportEntry />
        <Dialog title="Nouveau compte" actions={null}>
          <p>…</p>
        </Dialog>
      </>,
    );
    press("i", { ctrlKey: true });
    await new Promise((settle) => setTimeout(settle, 50));
    expect(
      screen.queryByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" }),
    ).not.toBeInTheDocument();
  });
});

describe("the keyboard help", () => {
  it("KSV-030, SHV-220: lists Ctrl+I among the keys that work everywhere", async () => {
    render(<KeyboardHelp />);
    press("F1");
    const dialog = await screen.findByRole("dialog", { name: "Raccourcis clavier" });
    expect(within(dialog).getByText("Importer…")).toBeVisible();
  });

  it("KSV-030: over the dialog import, the help lists the dialog's own keys", async () => {
    renderWithCache(
      <>
        <ImportEntry />
        <KeyboardHelp />
      </>,
    );
    press("i", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" });
    press("F1");
    const help = await screen.findByRole("dialog", { name: "Raccourcis clavier" });
    expect(within(help).getByText("Importer")).toBeVisible();
    expect(within(help).getByText("Annuler")).toBeVisible();
  });

  describe("the offer to replace an account's transactions", () => {
    // Invented accounts and counts.
    const current: ReplaceOffer = {
      account_id: "a-current",
      account_name: "Courant",
      transaction_count: 1_204,
      export_transaction_count: 1_236,
    };
    const savings: ReplaceOffer = {
      account_id: "a-savings",
      account_name: "Livret",
      transaction_count: 1,
      export_transaction_count: 1,
    };

    async function offered(offers: ReplaceOffer[]) {
      gateway.getImportFolder.mockResolvedValue(folder);
      gateway.getReplaceOffers.mockResolvedValue(offers);
      gateway.importFormerSoftware.mockResolvedValue(result);
      const dialog = await opened();
      await waitFor(() =>
        expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
          folder,
        ),
      );
      fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
      await within(dialog).findByRole("button", { name: "Remplacer ses transactions" });
      return dialog;
    }

    const replaced = () => gateway.importFormerSoftware.mock.calls.at(-1)?.[1];

    it("IMV-210, IMV-250-E1: the import asks about an account that has transactions, with its counts", async () => {
      const dialog = await offered([current]);
      expect(dialog).toHaveTextContent(
        "Le compte Courant a déjà 1 204 transactions. Son export en contient 1 236.",
      );
      expect(dialog).toHaveTextContent(
        "Remplacer supprime les 1 204 transactions du compte, modifications faites dans Budgeo comprises, et importe les 1 236 de l'export.",
      );
      expect(gateway.importFormerSoftware).not.toHaveBeenCalled();
    });

    it("IMV-250: one transaction each is said in the singular", async () => {
      const dialog = await offered([savings]);
      expect(dialog).toHaveTextContent(
        "Le compte Livret a déjà 1 transaction. Son export en contient 1.",
      );
      expect(dialog).toHaveTextContent(
        "Remplacer supprime l'unique transaction du compte, modifications faites dans Budgeo comprises, et importe celle de l'export.",
      );
    });

    it("IMV-270-E1, IMV-220: Escape leaves the account as it is and the import goes on", async () => {
      const dialog = await offered([current]);
      press("Escape");
      await within(dialog).findByRole("button", { name: "Terminé" });
      expect(replaced()).toEqual([]);
    });

    it("IMV-290-E1: Enter alone does nothing; the offer stays", async () => {
      const dialog = await offered([current]);
      press("Enter");
      expect(
        within(dialog).getByRole("button", { name: "Remplacer ses transactions" }),
      ).toBeVisible();
      expect(document.activeElement?.tagName).not.toBe("BUTTON");
      expect(gateway.importFormerSoftware).not.toHaveBeenCalled();
    });

    it("IMV-290: each offer opens with no button focused, after a button answered the last one", async () => {
      const dialog = await offered([current, savings]);
      expect(document.activeElement?.tagName).not.toBe("BUTTON");
      const replace = within(dialog).getByRole("button", { name: "Remplacer ses transactions" });
      replace.focus();
      fireEvent.click(replace);
      await waitFor(() => expect(dialog).toHaveTextContent("Le compte Livret"));
      expect(document.activeElement?.tagName).not.toBe("BUTTON");
      expect(dialog.contains(document.activeElement)).toBe(true);
    });

    it("IMV-230-E1: Ctrl+Enter replaces the account's transactions", async () => {
      const dialog = await offered([current]);
      press("Enter", { ctrlKey: true });
      await within(dialog).findByRole("button", { name: "Terminé" });
      expect(replaced()).toEqual(["a-current"]);
    });

    it("IMV-220, IMV-230: each account is asked about in turn, by its buttons", async () => {
      const dialog = await offered([current, savings]);
      fireEvent.click(within(dialog).getByRole("button", { name: "Le laisser tel quel" }));
      await waitFor(() => expect(dialog).toHaveTextContent("Le compte Livret"));
      fireEvent.click(within(dialog).getByRole("button", { name: "Remplacer ses transactions" }));
      await within(dialog).findByRole("button", { name: "Terminé" });
      expect(replaced()).toEqual(["a-savings"]);
    });

    it("IMV-210: a window gone while it asks imports nothing", async () => {
      gateway.getImportFolder.mockResolvedValue(folder);
      gateway.getReplaceOffers.mockResolvedValue([current]);
      const view = renderWithCache(<ImportEntry />);
      press("i", { ctrlKey: true });
      const dialog = await screen.findByRole("dialog", {
        name: "Importer depuis MS Comptes Bancaires",
      });
      await waitFor(() =>
        expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
          folder,
        ),
      );
      fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
      await within(dialog).findByRole("button", { name: "Remplacer ses transactions" });
      view.unmount();
      await act(async () => {});
      expect(gateway.importFormerSoftware).not.toHaveBeenCalled();
    });

    it("IMP-227-E1, IMV-280: the ticked box gives the answer for every other account", async () => {
      const dialog = await offered([current, savings]);
      fireEvent.click(
        within(dialog).getByRole("checkbox", {
          name: "Faire de même pour tous les autres comptes qui ont déjà des transactions",
        }),
      );
      press("Enter", { ctrlKey: true });
      await within(dialog).findByRole("button", { name: "Terminé" });
      expect(dialog).not.toHaveTextContent("Le compte Livret");
      expect(replaced()).toEqual(["a-current", "a-savings"]);
    });

    it("IMV-240-E1: each offer opens with the box not ticked, in the next run too", async () => {
      const dialog = await offered([current, savings]);
      const box = () =>
        within(dialog).getByRole("checkbox", {
          name: "Faire de même pour tous les autres comptes qui ont déjà des transactions",
        });
      expect(box()).not.toBeChecked();
      fireEvent.click(box());
      press("Escape");
      await within(dialog).findByRole("button", { name: "Terminé" });
      expect(replaced()).toEqual([]);
      press("Escape");
      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
      press("i", { ctrlKey: true });
      const again = await screen.findByRole("dialog", {
        name: "Importer depuis MS Comptes Bancaires",
      });
      await waitFor(() =>
        expect(within(again).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
          folder,
        ),
      );
      fireEvent.click(within(again).getByRole("button", { name: "Importer" }));
      await within(again).findByRole("button", { name: "Remplacer ses transactions" });
      expect(
        within(again).getByRole("checkbox", {
          name: "Faire de même pour tous les autres comptes qui ont déjà des transactions",
        }),
      ).not.toBeChecked();
    });
  });
});
