import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type {
  FolderProblem,
  MigrationPreview,
  MigrationProgress,
  MigrationRefusal,
  MigrationResult,
} from "../../bindings";
import { KeyboardHelp } from "../../shell/KeyboardHelp";
import { renderWithCache } from "../../test-support";
import { migrationGateway, type Result } from "./gateway";
import { MigrationEntry } from "./MigrationEntry";
import {
  browsed,
  FOLDER,
  failed,
  found,
  ok,
  onTo,
  opened,
  PREVIEW,
  press,
  RESULT,
  TITLE,
} from "./test-support";

vi.mock("./gateway", () => ({
  migrationGateway: {
    chooseMigrationFolder: vi.fn(),
    previewMigration: vi.fn(),
    previewMigrationAnswers: vi.fn(),
    migrateFormerSoftware: vi.fn(),
  },
}));

const gateway = vi.mocked(migrationGateway);

/** A promise the test settles when it chooses. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

function previews(preview: MigrationPreview) {
  gateway.previewMigration.mockResolvedValue(ok(preview));
  gateway.previewMigrationAnswers.mockResolvedValue(ok(preview));
}

const unusable = (
  problems: FolderProblem[],
  count = 1,
  refused: MigrationRefusal[] = [],
  refusedExports = refused.length,
) =>
  failed({
    code: "folder_unusable",
    problems,
    account_export_count: count,
    refused_export_count: refusedExports,
    refused,
  });

const HELD = { ...PREVIEW, holdings: { account_count: 3, transaction_count: 40 } };

const REVIEW = "Vérification";

async function reviewed() {
  const dialog = await found();
  await onTo(dialog, REVIEW);
  return dialog;
}

async function migrated(result: MigrationResult) {
  gateway.migrateFormerSoftware.mockResolvedValue(ok(result));
  const dialog = await reviewed();
  fireEvent.click(dialog.getByRole("button", { name: "Migrer" }));
  await dialog.findByRole("button", { name: "Terminé" });
  return dialog;
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.chooseMigrationFolder.mockResolvedValue(ok(FOLDER));
  previews(PREVIEW);
});

describe("the migration's first step", () => {
  it("SHV-220, IMV-010, IMV-070: the entry opens the dialog, which says what it needs", async () => {
    const dialog = await opened();
    expect(dialog.getByRole("textbox", { name: "Dossier" })).toHaveValue("");
    for (const need of [
      "L'export XML de chaque compte",
      "L'état « Détail des soldes par classeur »",
      "L'état « Liste des rubriques »",
      "L'export des tiers (CSV)",
    ]) {
      expect(dialog.getByText(need)).toBeVisible();
    }
    expect(dialog.getByRole("button", { name: "Continuer" })).toBeDisabled();
  });

  it("SHV-220: no key opens the dialog, and the entry goes with the navigation", async () => {
    const { unmount } = renderWithCache(<MigrationEntry />);
    press("i", { ctrlKey: true });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    unmount();
    renderWithCache(<MigrationEntry folded />);
    expect(screen.queryByRole("button", { name: "Migration…" })).not.toBeInTheDocument();
  });

  it("IMV-020: no folder chosen leaves the dialog as it was", async () => {
    gateway.chooseMigrationFolder.mockResolvedValue(ok(null));
    const dialog = await opened();
    fireEvent.click(dialog.getByRole("button", { name: "Parcourir…" }));
    await waitFor(() => expect(gateway.chooseMigrationFolder).toHaveBeenCalledTimes(1));
    expect(dialog.getByRole("textbox", { name: "Dossier" })).toHaveValue("");
    expect(gateway.previewMigration).not.toHaveBeenCalled();
  });

  it("IMV-030, IMV-080, IMV-090: the folder is read at once, then what is found is said", async () => {
    const reading = deferred<Result<MigrationPreview>>();
    let report: (progress: MigrationProgress) => void = () => {};
    gateway.previewMigration.mockImplementation((_language, onProgress) => {
      report = onProgress;
      return reading.promise;
    });
    const dialog = await opened();
    await browsed(dialog);
    act(() => report({ done: 1, count: 3 }));
    expect(await dialog.findByText("Lecture du dossier… 1 compte sur 3.")).toBeVisible();
    await act(async () =>
      reading.resolve(
        ok({
          ...PREVIEW,
          refused_export_count: 1,
          result: {
            ...RESULT,
            refused: [{ what: "Abîmé", at: null, reason: { code: "unreadable", line: 12 } }],
          },
        }),
      ),
    );
    expect(await dialog.findByText("4 trouvés, 1 refusé(s)")).toBeVisible();
    expect(dialog.getAllByText("Trouvé")).toHaveLength(3);
    expect(dialog.getByText("1 refusé : il ne sera pas migré")).toBeVisible();
    expect(dialog.getByText("Illisible à la ligne 12.")).toBeVisible();
  });

  it("IMV-S5, IMV-090, IMV-450: every problem is shown at once, and nobody goes on", async () => {
    gateway.previewMigration.mockResolvedValue(
      unusable(["no_category_report", "payee_export_unreadable"]),
    );
    const dialog = await opened();
    await browsed(dialog);
    expect(await dialog.findByText("Absent du dossier")).toBeVisible();
    expect(dialog.getByText("Illisible")).toBeVisible();
    expect(dialog.getByText("1 trouvé")).toBeVisible();
    expect(
      dialog.getByText(
        "Ajoutez ou refaites les fichiers signalés, puis choisissez de nouveau le dossier.",
      ),
    ).toBeVisible();
    press("Enter", { ctrlKey: true });
    expect(dialog.getByRole("button", { name: "Continuer" })).toBeDisabled();
    expect(gateway.previewMigrationAnswers).not.toHaveBeenCalled();
  });

  it("IMV-090: the exports refused are counted in a folder that lacks a file", async () => {
    gateway.previewMigration.mockResolvedValue(unusable(["no_payee_export"], 4, [], 3));
    const dialog = await opened();
    await browsed(dialog);
    expect(await dialog.findByText("4 trouvés, 3 refusé(s)")).toBeVisible();
    expect(dialog.getByText("Absent du dossier")).toBeVisible();
  });

  it.each<[FolderProblem, string]>([
    ["no_account_export", "Absent du dossier"],
    ["no_account_group_report", "Absent du dossier"],
    ["several_account_group_reports", "Plusieurs dans le dossier"],
    ["account_group_report_unreadable", "Illisible"],
    ["several_category_reports", "Plusieurs dans le dossier"],
    ["category_report_unreadable", "Illisible"],
    ["no_payee_export", "Absent du dossier"],
    ["not_a_payee_export", "Absent du dossier"],
    ["several_payee_exports", "Plusieurs dans le dossier"],
  ])("IMV-090: %s is said beside what it is about", async (problem, text) => {
    gateway.previewMigration.mockResolvedValue(unusable([problem]));
    const dialog = await opened();
    await browsed(dialog);
    expect(await dialog.findByText(text)).toBeVisible();
  });

  it("IMV-440: of a folder that cannot be read, nothing else is said", async () => {
    gateway.previewMigration.mockResolvedValue(unusable(["folder_unreadable"], 0));
    const dialog = await opened();
    await browsed(dialog);
    expect(await dialog.findByText("Ce dossier ne peut pas être lu.")).toBeVisible();
    expect(dialog.queryByText("Trouvé")).toBeNull();
  });

  it("IMV-S22, IMV-520: with no usable account export, each is listed with its reason", async () => {
    gateway.previewMigration.mockResolvedValue(
      unusable(["no_usable_account_export"], 1, [
        { what: "Abîmé", at: null, reason: { code: "file_unreadable" } },
      ]),
    );
    const dialog = await opened();
    await browsed(dialog);
    expect(
      await dialog.findByText("Aucun des exports de compte ne peut être migré."),
    ).toBeVisible();
    expect(dialog.getByText("Abîmé")).toBeVisible();
    expect(dialog.getByText("1 trouvé, 1 refusé(s)")).toBeVisible();
    expect(dialog.getByRole("button", { name: "Continuer" })).toBeDisabled();
  });

  it("IMV-S25, IMV-540: with no transaction to bring, the owner cannot go on", async () => {
    gateway.previewMigration.mockResolvedValue(
      unusable(
        ["no_transaction"],
        2,
        [
          { what: "Vieux groupe", at: null, reason: { code: "name_too_long" } },
          { what: "PEL", at: null, reason: { code: "account_group_refused" } },
        ],
        1,
      ),
    );
    const dialog = await opened();
    await browsed(dialog);
    expect(
      await dialog.findByText(
        "Aucun export de compte pouvant être migré ne contient de transaction.",
      ),
    ).toBeVisible();
    expect(dialog.getByText("Vieux groupe")).toBeVisible();
    // IMV-090: one export is refused; the account group is not one.
    expect(dialog.getByText("2 trouvés, 1 refusé(s)")).toBeVisible();
    expect(dialog.getByRole("button", { name: "Continuer" })).toBeDisabled();
  });

  it("IMV-040: Escape leaves the dialog, migrates nothing and forgets the folder", async () => {
    const dialog = await reviewed();
    expect(dialog.getByRole("button", { name: "Migrer" })).toHaveFocus();
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Migration…" }));
    const again = within(await screen.findByRole("dialog"));
    expect(again.getByRole("textbox", { name: "Dossier" })).toHaveValue("");
  });
});

describe("the migration's last step", () => {
  it("IMV-S1, IMV-300, IMV-390: with nothing to ask, the second step of two says what comes", async () => {
    const dialog = await reviewed();
    expect(dialog.getByText(/^Étape 2 sur 2/)).toBeVisible();
    expect(dialog.getByText("Courant")).toBeVisible();
    expect(dialog.getByText("900")).toBeVisible();
    expect(dialog.queryByRole("checkbox")).toBeNull();
    fireEvent.click(dialog.getByRole("button", { name: "Retour" }));
    expect(dialog.getByRole("textbox", { name: "Dossier" })).toHaveValue(FOLDER);
  });

  it("IMV-S2, IMV-240, IMV-290, IMV-400, IMV-470: an erasure is confirmed by its box", async () => {
    previews(HELD);
    gateway.migrateFormerSoftware.mockResolvedValue(ok(RESULT));
    const dialog = await reviewed();
    expect(dialog.getByText("Budgeo n'est pas vide")).toBeVisible();
    expect(
      dialog.getByText(/^Ses 3 comptes et leurs 40 transactions, ses groupes de comptes/),
    ).toBeVisible();
    const box = dialog.getByRole("checkbox", { name: "Effacer le contenu actuel de Budgeo" });
    const main = dialog.getByRole("button", { name: "Effacer et migrer" });
    expect(box).not.toBeChecked();
    expect(main).toBeDisabled();
    press("Enter", { ctrlKey: true });
    fireEvent.click(box);
    expect(main).toBeEnabled();
    press("Enter");
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
    press("Enter", { ctrlKey: true });
    await dialog.findByText("Votre historique est dans Budgeo.");
    expect(gateway.migrateFormerSoftware).toHaveBeenCalledWith(
      "fr",
      { matches: [], wordings: [], new_accounts: [] },
      true,
      expect.any(Function),
    );
  });

  it.each([
    [1, 1, /^Son compte et sa transaction, ses groupes/],
    [1, 2, /^Son compte et ses 2 transactions, ses groupes/],
    [2, 0, /^Ses 2 comptes, ses groupes/],
  ])("IMV-470: %i accounts and %i transactions are said in words", async (a, b, text) => {
    previews({ ...PREVIEW, holdings: { account_count: a, transaction_count: b } });
    const dialog = await reviewed();
    expect(dialog.getByText(text)).toBeVisible();
  });

  it("IMV-S4, IMV-050, IMV-150: a failure says so, and the erasure is confirmed again", async () => {
    previews(HELD);
    gateway.migrateFormerSoftware.mockResolvedValue(failed({ code: "storage_failure" }));
    const dialog = await reviewed();
    fireEvent.click(dialog.getByRole("checkbox"));
    press("Enter", { ctrlKey: true });
    expect(
      await dialog.findByText(
        "La migration n'a pas pu aboutir. Budgeo est resté tel quel : réessayez.",
      ),
    ).toBeVisible();
    expect(dialog.getByRole("checkbox")).not.toBeChecked();
    expect(dialog.getByRole("button", { name: "Effacer et migrer" })).toBeDisabled();
  });

  it("IMV-050: a progress that comes after a failure does not show the migration again", async () => {
    let report: (progress: MigrationProgress) => void = () => {};
    gateway.migrateFormerSoftware.mockImplementation(async (_l, _answers, _erase, onProgress) => {
      report = onProgress;
      return failed({ code: "storage_failure" });
    });
    const dialog = await reviewed();
    press("Enter", { ctrlKey: true });
    await dialog.findByRole("alert");
    act(() => report({ done: 3, count: 3 }));
    expect(dialog.queryByRole("progressbar")).toBeNull();
    expect(dialog.getByRole("button", { name: "Migrer" })).toBeEnabled();
  });

  it("IMV-S17, IMV-490: a folder that changed is said, and is chosen again from the first step", async () => {
    gateway.migrateFormerSoftware.mockResolvedValue(failed({ code: "folder_changed" }));
    const dialog = await reviewed();
    press("Enter", { ctrlKey: true });
    expect(await dialog.findByText(/^Le dossier a changé depuis sa lecture\./)).toBeVisible();
    fireEvent.click(dialog.getByRole("button", { name: "Retour" }));
    expect(dialog.getByRole("button", { name: "Parcourir…" })).toBeVisible();
    expect(dialog.queryByText(/^Le dossier a changé/)).toBeNull();
  });

  it("IMV-050, IMP-014: refused because Budgeo is no longer empty, it asks for the erasure", async () => {
    const dialog = await reviewed();
    gateway.previewMigrationAnswers.mockResolvedValue(ok(HELD));
    gateway.migrateFormerSoftware.mockResolvedValue(failed({ code: "not_empty" }));
    press("Enter", { ctrlKey: true });
    expect(await dialog.findByText("Budgeo n'est pas vide")).toBeVisible();
    expect(dialog.getByRole("alert")).toBeVisible();
    expect(dialog.getByRole("button", { name: "Effacer et migrer" })).toBeDisabled();
  });

  it("IMV-130, IMV-140, IMV-080: while it migrates, no key of the dialog acts, F1 does", async () => {
    let report: (progress: MigrationProgress) => void = () => {};
    gateway.migrateFormerSoftware.mockImplementation((_language, _answers, _erase, onProgress) => {
      report = onProgress;
      return new Promise(() => {});
    });
    render(<KeyboardHelp />);
    const dialog = await reviewed();
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(gateway.migrateFormerSoftware).toHaveBeenCalledTimes(1));
    act(() => report({ done: 2, count: 3 }));
    expect(await dialog.findByText("Migration en cours… 2 comptes sur 3.")).toBeVisible();
    expect(dialog.queryByRole("button", { name: "Annuler" })).toBeNull();
    press("Escape");
    press("Enter", { ctrlKey: true });
    expect(screen.getByRole("dialog", { name: TITLE })).toBeInTheDocument();
    expect(gateway.migrateFormerSoftware).toHaveBeenCalledTimes(1);
    press("F1");
    expect(await screen.findByRole("dialog", { name: "Raccourcis clavier" })).toBeVisible();
  });
});

describe("the migration's result", () => {
  it("IMV-100, IMV-480: it counts what was brought, and asks for the investments' value", async () => {
    const dialog = await migrated({
      ...RESULT,
      accounts_created: 9,
      investments: ["PEA", "Retraite"],
      accounts_to_sort: 1,
      transactions_created: 12_480,
      transfers_created: 1_840,
      moves_left_plain: 35,
    });
    for (const text of [
      /^9 comptes, dont 2 placements suivis, dans 2 groupes de comptes ; 1 est dans À classer, clôturé\.$/,
      /^5 catégories et 30 tiers\.$/,
      /^12\s480 transactions, dont 1\s840 virements entre deux comptes\.$/,
      /^35 virements sont devenus des dépenses ou des revenus\.$/,
      /^Saisissez maintenant la valeur de vos placements : PEA, Retraite\.$/,
    ]) {
      expect(dialog.getByText(text)).toBeVisible();
    }
  });

  it("IMV-100: a part whose count is zero is left out", async () => {
    const dialog = await migrated({
      ...RESULT,
      accounts_created: 1,
      account_groups: 0,
      categories_created: 0,
      transfers_created: 0,
    });
    expect(dialog.getByText("1 compte.")).toBeVisible();
    expect(dialog.getByText("30 tiers.")).toBeVisible();
    expect(dialog.queryByText(/virement|catégorie|Saisissez/)).toBeNull();
  });

  it("IMV-110, IMV-160: what is refused is listed with its reason, by its line without a name", async () => {
    const dialog = await migrated({
      ...RESULT,
      refused: [
        { what: "Courant", at: null, reason: { code: "invalid_transaction", line: 42 } },
        { what: "Titres", at: null, reason: { code: "not_an_account_export" } },
        { what: "Cinquième niveau", at: null, reason: { code: "too_deep" } },
        { what: "Livret", at: null, reason: { code: "account_group_refused" } },
        { what: "Maison", at: null, reason: { code: "category_name_repeated" } },
        { what: "Loyer", at: null, reason: { code: "category_group_refused" } },
        { what: "BOULANGERIE", at: null, reason: { code: "payee_name_repeated" } },
        { what: "Bavard", at: null, reason: { code: "note_too_long" } },
        { what: " ", at: { file: "payee_export", line: 203 }, reason: { code: "name_empty" } },
      ],
    });
    for (const text of [
      "9 refusés",
      "La transaction de la ligne 42 ne peut pas être migrée.",
      "Une catégorie est au plus à quatre niveaux de profondeur.",
      "Son groupe de comptes a été refusé.",
      "Une autre catégorie de la liste porte ce nom.",
      "La catégorie qui la contient a été refusée.",
      "Un autre tiers de l'export porte ce nom.",
      "La note dépasse 2 000 caractères.",
      "Export des tiers, ligne 203",
    ]) {
      expect(dialog.getByText(text)).toBeVisible();
    }
  });

  it.each(["Enter", "Escape"])("IMV-380, IMV-060: %s in done leaves the dialog", async (key) => {
    await migrated(RESULT);
    press(key);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("IMV-060: Done leaves the dialog", async () => {
    const dialog = await migrated(RESULT);
    fireEvent.click(dialog.getByRole("button", { name: "Terminé" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });
});

describe("the keyboard help", () => {
  it("KSV-030, SHV-220: the migration has no key among those that work everywhere", async () => {
    render(<KeyboardHelp />);
    press("F1");
    const help = within(await screen.findByRole("dialog", { name: "Raccourcis clavier" }));
    expect(help.queryByText("Migration…")).toBeNull();
  });

  it("KSV-030: over the dialog, the help lists the keys of its step", async () => {
    render(<KeyboardHelp />);
    await reviewed();
    press("F1");
    const help = within(await screen.findByRole("dialog", { name: "Raccourcis clavier" }));
    expect(help.getByText("Migrer")).toBeVisible();
    expect(help.getByText("Annuler")).toBeVisible();
  });
});
