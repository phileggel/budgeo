import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type {
  MigrationError,
  MigrationPreview,
  MigrationProgress,
  MigrationResult,
} from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { Dialog } from "../../ui/Dialog";
import { migrationGateway, type Result } from "./gateway";
import { MigrationEntry } from "./MigrationEntry";

vi.mock("./gateway", () => ({
  migrationGateway: {
    chooseMigrationFolder: vi.fn(),
    previewMigration: vi.fn(),
    migrateFormerSoftware: vi.fn(),
  },
}));

const gateway = vi.mocked(migrationGateway);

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

const ok = <T,>(data: T): Result<T> => ({ status: "ok", data });
const failed = (error: MigrationError): Result<never> => ({ status: "error", error });

const folder = "C:\\Exports exemple";
const result: MigrationResult = {
  accounts_created: 2,
  accounts_to_sort: 1,
  account_groups: 2,
  categories_created: 5,
  payees_created: 30,
  transactions_created: 1,
  transfers_created: 0,
  moves_left_plain: 0,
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

const preview: MigrationPreview = {
  accounts: [],
  result,
  one_sided: [],
  several: [],
  holdings: null,
};

function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

async function opened() {
  renderWithCache(<MigrationEntry />);
  press("i", { ctrlKey: true });
  return screen.findByRole("dialog", { name: "Importer depuis MS Comptes Bancaires" });
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.chooseMigrationFolder.mockResolvedValue(ok(folder));
  gateway.previewMigration.mockResolvedValue(ok(preview));
});

/** IMV-020: the folder chosen through "Browse…". */
async function browsed(dialog: HTMLElement) {
  fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
  await waitFor(() =>
    expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue(
      folder,
    ),
  );
}

describe("the dialog migration", () => {
  it("SHV-220, IMV-010: Ctrl+I, or a click on Import…, opens the dialog with no folder", async () => {
    renderWithCache(<MigrationEntry />);
    fireEvent.click(screen.getByRole("button", { name: "Importer…" }));
    const dialog = await screen.findByRole("dialog", {
      name: "Importer depuis MS Comptes Bancaires",
    });
    expect(within(dialog).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue("");
  });

  it("IMV-070: the field is empty again when the dialog opens again", async () => {
    await browsed(await opened());
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    press("i", { ctrlKey: true });
    const again = await screen.findByRole("dialog");
    expect(within(again).getByRole("textbox", { name: "Dossier des exports" })).toHaveValue("");
  });

  it("IMV-020: Browse… fills the field with the folder chosen", async () => {
    gateway.chooseMigrationFolder.mockResolvedValue(ok(folder));
    const dialog = await opened();
    await browsed(dialog);
  });

  it("IMV-070: Import with no folder says to choose one", async () => {
    const dialog = await opened();
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText("Choisissez le dossier des exports.")).toBeVisible();
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
  });

  /** The dialog once it has imported, with this result. */
  async function imported(done: MigrationResult) {
    gateway.migrateFormerSoftware.mockResolvedValue(ok(done));
    const dialog = await opened();
    await browsed(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    await within(dialog).findByRole("button", { name: "Terminé" });
    return dialog;
  }

  it("IMV-100: the result counts the transactions migrated and their transfers", async () => {
    const dialog = await imported({
      ...result,
      transactions_created: 12_480,
      transfers_created: 1_840,
    });
    expect(within(dialog).getByText(/^12\s480 transactions importées\.$/)).toBeVisible();
    expect(within(dialog).getByText(/^1\s840 virements liés entre deux comptes\.$/)).toBeVisible();
  });

  it("IMV-100: the transfers that became expenses or income are counted, when there are some", async () => {
    const dialog = await imported({ ...result, moves_left_plain: 35 });
    expect(
      within(dialog).getByText("35 virements sont devenus des dépenses ou des revenus."),
    ).toBeVisible();
  });

  it("IMV-100: with no move between two accounts, no line speaks of transfers", async () => {
    const dialog = await imported(result);
    expect(within(dialog).getByText("1 transaction importée.")).toBeVisible();
    expect(within(dialog).queryByText(/virement/)).toBeNull();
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
    gateway.migrateFormerSoftware.mockResolvedValue(
      ok({
        ...result,
        refused: [
          { what: "", at: { file: "category_report", line: 14 }, reason: { code: "name_empty" } },
          { what: " ", at: { file: "payee_export", line: 203 }, reason: { code: "name_empty" } },
        ],
      }),
    );
    const dialog = await opened();
    await browsed(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    expect(await within(dialog).findByText("Rapport des catégories, ligne 14")).toBeVisible();
    expect(within(dialog).getByText("Export des tiers, ligne 203")).toBeVisible();
    expect(within(dialog).getAllByText("Le nom est vide.")).toHaveLength(2);
  });

  it("IMV-030, IMV-080, IMV-100, IMV-110, IMV-130: it imports, shows its progress, then the result", async () => {
    const running = deferred<Result<MigrationResult>>();
    let report: (progress: MigrationProgress) => void = () => {};
    gateway.migrateFormerSoftware.mockImplementation((_language, _erase, onProgress) => {
      report = onProgress;
      return running.promise;
    });
    const dialog = await opened();
    await browsed(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    await waitFor(() =>
      expect(gateway.migrateFormerSoftware).toHaveBeenCalledWith("fr", false, expect.any(Function)),
    );
    // IMP-022: the migration accepts only a folder previewed before it.
    expect(gateway.previewMigration).toHaveBeenCalledWith("fr", expect.any(Function));
    act(() => report({ done: 1, count: 3 }));
    expect(
      await within(dialog).findByText("Import en cours… 1 export de compte sur 3."),
    ).toBeVisible();
    press("Escape");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await act(async () => running.resolve(ok(result)));
    expect(
      await within(dialog).findByText(
        "2 comptes importés dans 2 groupes de comptes, 1 compte mis dans À classer et clôturé.",
      ),
    ).toBeVisible();
    expect(within(dialog).getByText("5 catégories importées.")).toBeVisible();
    expect(within(dialog).getByText("30 tiers importés.")).toBeVisible();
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

  it("IMV-S5, IMV-090: every problem of the folder is said at once, and nothing is migrated", async () => {
    gateway.previewMigration.mockResolvedValue(
      failed({
        code: "folder_unusable",
        problems: ["no_category_report", "payee_export_unreadable"],
        account_export_count: 1,
        refused: [],
      }),
    );
    const dialog = await opened();
    await browsed(dialog);
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText(
        "Ce dossier ne contient pas la liste des rubriques. L'export des tiers ne peut pas être lu.",
      ),
    ).toBeVisible();
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
  });

  it("IMV-040: Escape leaves the dialog and imports nothing", async () => {
    await opened();
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
  });
});

describe("the dialog migration, its other paths", () => {
  it("IMV-020: no folder chosen leaves the dialog as it was; a folder chosen after a refusal clears it", async () => {
    gateway.chooseMigrationFolder.mockResolvedValueOnce(ok(null)).mockResolvedValueOnce(ok(folder));
    const dialog = await opened();
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText("Choisissez le dossier des exports.")).toBeVisible();
    fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
    await waitFor(() => expect(gateway.chooseMigrationFolder).toHaveBeenCalledTimes(1));
    expect(within(dialog).getByText("Choisissez le dossier des exports.")).toBeVisible();
    fireEvent.click(within(dialog).getByRole("button", { name: "Parcourir…" }));
    await waitFor(() =>
      expect(within(dialog).queryByText("Choisissez le dossier des exports.")).toBeNull(),
    );
  });

  it.each([
    ["folder_unreadable", "Ce dossier ne peut pas être lu."],
    ["no_usable_account_export", "Aucun des exports de compte ne peut être migré."],
    ["no_account_group_report", "Ce dossier ne contient pas l'état des soldes par classeur."],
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
  ] as const)("IMV-090: %s says why under the field", async (problem, text) => {
    gateway.previewMigration.mockResolvedValue(
      failed({
        code: "folder_unusable",
        problems: [problem],
        account_export_count: 0,
        refused: [],
      }),
    );
    const dialog = await opened();
    await browsed(dialog);
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText(text)).toBeVisible();
  });

  it.each([
    ["not_empty", "Budgeo n'est pas vide."],
    [
      "folder_changed",
      "Le dossier a changé depuis sa lecture. Budgeo est resté tel quel : choisissez-le de nouveau.",
    ],
  ] as const)("IMP-014, IMP-022: %s refuses the migration and says why", async (code, text) => {
    gateway.migrateFormerSoftware.mockResolvedValue(failed({ code }));
    const dialog = await opened();
    await browsed(dialog);
    press("Enter", { ctrlKey: true });
    expect(await within(dialog).findByText(text)).toBeVisible();
  });

  it("IMV-050, IMV-150: a migration that cannot finish says nothing was imported", async () => {
    gateway.migrateFormerSoftware.mockResolvedValue(failed({ code: "storage_failure" }));
    const dialog = await opened();
    await browsed(dialog);
    press("Enter", { ctrlKey: true });
    expect(
      await within(dialog).findByText(
        "L'import n'a pas pu aboutir. Rien n'a été importé : réessayez.",
      ),
    ).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Importer" })).toBeVisible();
  });

  it("IMV-060: Enter, or Escape, in done leaves the dialog", async () => {
    gateway.migrateFormerSoftware.mockResolvedValue(ok(result));
    for (const key of ["Enter", "Escape"]) {
      const { unmount } = renderWithCache(<MigrationEntry />);
      press("i", { ctrlKey: true });
      const dialog = await screen.findByRole("dialog");
      await browsed(dialog);
      press("Enter", { ctrlKey: true });
      await within(dialog).findByRole("button", { name: "Terminé" });
      press(key);
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
      unmount();
    }
  });

  it("IMV-140: while it imports, Ctrl+Enter does nothing and F1 still opens the help", async () => {
    gateway.migrateFormerSoftware.mockReturnValue(new Promise(() => {}));
    renderWithCache(
      <>
        <MigrationEntry />
        <KeyboardHelp />
      </>,
    );
    press("i", { ctrlKey: true });
    const dialog = await screen.findByRole("dialog");
    await browsed(dialog);
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(gateway.migrateFormerSoftware).toHaveBeenCalledTimes(1));
    press("Enter", { ctrlKey: true });
    expect(gateway.migrateFormerSoftware).toHaveBeenCalledTimes(1);
    press("F1");
    expect(await screen.findByRole("dialog", { name: "Raccourcis clavier" })).toBeVisible();
  });

  it("SHV-220: while another dialog is open, Ctrl+I does nothing", async () => {
    renderWithCache(
      <>
        <MigrationEntry />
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

  it("KSV-030: over the dialog migration, the help lists the dialog's own keys", async () => {
    renderWithCache(
      <>
        <MigrationEntry />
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
});
