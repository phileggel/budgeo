import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ImportProgress, ImportResult } from "../../bindings";
import { renderWithCache } from "../../test-support";
import { Dialog } from "../../ui/Dialog";
import { KeyboardHelp } from "../shell/KeyboardHelp";
import { importGateway } from "./gateway";
import { ImportEntry } from "./ImportEntry";

vi.mock("./gateway", () => ({
  importGateway: {
    getImportFolder: vi.fn(),
    chooseImportFolder: vi.fn(),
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
  refused: [{ what: "Abîmé.xml", reason: { code: "unreadable", line: 12 } }],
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

  it("IMV-030, IMV-080, IMV-100, IMV-110, IMV-130: it imports, shows its progress, then the result", async () => {
    gateway.getImportFolder.mockResolvedValue(folder);
    const running = deferred<ImportResult>();
    let report: (progress: ImportProgress) => void = () => {};
    gateway.importFormerSoftware.mockImplementation((_language, onProgress) => {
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
      expect(gateway.importFormerSoftware).toHaveBeenCalledWith("fr", expect.any(Function)),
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
    expect(within(dialog).getByText("1 refusé")).toBeVisible();
    expect(within(dialog).getByText("Illisible à la ligne 12.")).toBeVisible();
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

  it("IMV-050: an import stopped before its end shows the result so far and the failure", async () => {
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
      await within(dialog).findByText("La modification n'a pas pu être enregistrée."),
    ).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Terminé" })).toBeVisible();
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
});
