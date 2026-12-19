import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { MigrationAnswers, MigrationPreview } from "../../bindings";
import { migrationGateway, type Result } from "./gateway";
import {
  browsed,
  choose,
  FOLDER,
  failed,
  found,
  move,
  ok,
  onTo,
  PREVIEW,
  press,
  RESULT,
  wording,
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

const SEVERAL = "Virements à plusieurs correspondances";
const WORDINGS = "Virements sans contrepartie";
const REVIEW = "Vérification";

function previews(preview: MigrationPreview) {
  gateway.previewMigration.mockResolvedValue(ok(preview));
  gateway.previewMigrationAnswers.mockResolvedValue(ok(preview));
}

/** The answers of the last preview asked for. */
function lastAnswers(): MigrationAnswers {
  const call = gateway.previewMigrationAnswers.mock.lastCall;
  if (!call) throw new Error("no preview was asked for");
  return call[1];
}

beforeEach(() => {
  vi.resetAllMocks();
  gateway.chooseMigrationFolder.mockResolvedValue(ok(FOLDER));
  gateway.migrateFormerSoftware.mockResolvedValue(ok(RESULT));
});

const out = move(0, "Courant", { amount: -5_000_000, payee_name: "Épargne" });
const first = move(1, "Livret");
const second = move(2, "Compte joint", { transaction_date: "2024-03-06" });

describe("the step of the transfers with several matches", () => {
  const preview = {
    ...PREVIEW,
    choices: [{ transaction: out, candidates: [first, second], suggestion: 1 }],
    wordings: [wording("JOINT")],
  };
  const FIELD = "L'autre côté de Épargne, 05/03/2024";

  it("IMV-S12, IMV-310, IMV-370: a candidate chosen is the other side, then the wordings come", async () => {
    previews(preview);
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    expect(dialog.getByText(/^Étape 2 sur 4/)).toBeVisible();
    expect(dialog.getByText("0 réponse sur 1")).toBeVisible();
    const list = dialog.getByRole("combobox", { name: FIELD });
    expect(list).toHaveFocus();
    fireEvent.change(list, { target: { value: "2" } });
    expect(await dialog.findByText("1 réponse sur 1")).toBeVisible();
    expect(lastAnswers().matches).toEqual([{ position: 0, other_side: 2 }]);
    await onTo(dialog, WORDINGS);
    fireEvent.click(dialog.getByRole("button", { name: "Retour" }));
    expect(dialog.getByRole("combobox", { name: FIELD })).toHaveValue("2");
  });

  it("IMV-S13, IMV-340: Accept answers with the candidate suggested", async () => {
    previews(preview);
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    expect(dialog.getByText("Suggestion : Livret · 05/03/2024")).toBeInTheDocument();
    fireEvent.click(dialog.getByRole("button", { name: /^Accepter la suggestion pour Épargne/ }));
    expect(dialog.getByRole("combobox", { name: FIELD })).toHaveValue("1");
    await waitFor(() => expect(lastAnswers().matches).toEqual([{ position: 0, other_side: 1 }]));
  });

  it("IMV-S24, IMV-370: None answers that neither matches, and Choose… takes it back", async () => {
    previews(preview);
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    choose(dialog, FIELD, "Aucune");
    await waitFor(() => expect(lastAnswers().matches).toEqual([{ position: 0, other_side: null }]));
    choose(dialog, FIELD, "Choisir…");
    await waitFor(() => expect(lastAnswers().matches).toEqual([]));
    expect(await dialog.findByText("0 réponse sur 1")).toBeVisible();
  });

  it("IMP-390: a candidate chosen for a transfer is offered to no other", async () => {
    const other = move(3, "Courant", { amount: -5_000_000, payee_name: "Loyer" });
    previews({
      ...preview,
      choices: [
        { transaction: out, candidates: [first, second], suggestion: null },
        { transaction: other, candidates: [first, second], suggestion: 1 },
      ],
    });
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    fireEvent.change(dialog.getByRole("combobox", { name: FIELD }), { target: { value: "1" } });
    const list = dialog.getByRole("combobox", { name: /Loyer/ });
    expect(within(list).queryByRole("option", { name: /^Livret/ })).toBeNull();
    expect(within(list).getByRole("option", { name: /^Compte joint/ })).toBeInTheDocument();
    expect(dialog.queryByRole("button", { name: /^Accepter la suggestion/ })).toBeNull();
  });

  it("IMV-390, IMV-310: the steps follow the answers; with no wording left, the last one comes", async () => {
    previews(preview);
    gateway.previewMigrationAnswers.mockImplementation(async (_language, { matches }) =>
      ok(matches.length > 0 ? { ...preview, wordings: [] } : preview),
    );
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    expect(dialog.getByText(/^Étape 2 sur 4/)).toBeVisible();
    choose(dialog, FIELD, "Aucune");
    expect(await dialog.findByText(/^Étape 2 sur 3/)).toBeVisible();
    await onTo(dialog, REVIEW);
  });

  it("the last answer's preview is the one shown, even when an earlier one ends after it", async () => {
    previews(preview);
    const dialog = await found();
    await onTo(dialog, SEVERAL);
    let late: (result: Result<MigrationPreview>) => void = () => {};
    gateway.previewMigrationAnswers
      .mockReturnValueOnce(
        new Promise((settle) => {
          late = settle;
        }),
      )
      .mockResolvedValueOnce(ok({ ...preview, wordings: [] }));
    choose(dialog, FIELD, "Aucune");
    fireEvent.change(dialog.getByRole("combobox", { name: FIELD }), { target: { value: "1" } });
    expect(await dialog.findByText(/^Étape 2 sur 3/)).toBeVisible();
    await act(async () => late(ok(preview)));
    expect(dialog.getByText(/^Étape 2 sur 3/)).toBeVisible();
  });
});

describe("the step of the transfers with one side", () => {
  const preview = {
    ...PREVIEW,
    wordings: [
      wording("VIR PEA", { suggestion: "PEA" }),
      wording("RETRAITE"),
      wording("AMIS", { incoming: 3_000_000 }),
      wording(""),
    ],
  };
  const PENSION = "Ce qu'est RETRAITE";

  async function asked(shown: MigrationPreview = preview) {
    previews(shown);
    const dialog = await found();
    await onTo(dialog, WORDINGS);
    return dialog;
  }

  it("IMV-S11, IMV-320, IMV-460: without an answer, one goes on to the last step", async () => {
    const dialog = await asked();
    expect(dialog.getByText(/^10 virements ont été reliés\. Il reste 48 virements/)).toBeVisible();
    expect(dialog.getByText("Sans tiers ni note")).toBeVisible();
    expect(dialog.getByText("0 réponse sur 4")).toBeVisible();
    await onTo(dialog, REVIEW);
    press("Enter", { ctrlKey: true });
    await dialog.findByText("Votre historique est dans Budgeo.");
  });

  it("IMV-S8, IMV-340: Accept attaches the wording to the account suggested", async () => {
    const dialog = await asked();
    fireEvent.click(dialog.getByRole("button", { name: "Accepter la suggestion pour VIR PEA" }));
    expect(dialog.getByText("1 réponse sur 4")).toBeVisible();
    await onTo(dialog, REVIEW);
    const answers = {
      matches: [],
      wordings: [{ wording: "VIR PEA", becomes: { kind: "listed_account", account_name: "PEA" } }],
      new_accounts: [],
    };
    expect(lastAnswers()).toEqual(answers);
    press("Enter", { ctrlKey: true });
    await waitFor(() =>
      expect(gateway.migrateFormerSoftware).toHaveBeenCalledWith(
        "fr",
        answers,
        false,
        expect.any(Function),
      ),
    );
  });

  it("IMV-350: Accept the suggestions accepts those not answered yet, and only them", async () => {
    const dialog = await asked({
      ...preview,
      wordings: ["A", "B", "C"].map((text) => wording(text, { suggestion: "PEA" })),
    });
    choose(dialog, "Ce qu'est B", "Dépenses ou revenus");
    fireEvent.click(dialog.getByRole("button", { name: "Accepter les 2 suggestions" }));
    await waitFor(() => expect(dialog.getByText("3 réponses sur 3")).toBeVisible());
    expect(dialog.queryByRole("button", { name: /^Accepter/ })).toBeNull();
    expect(dialog.getByRole("combobox", { name: "Ce qu'est B" })).toHaveValue("plain");
  });

  it("IMV-S9, IMV-S26, IMV-360, IMV-410, IMV-420: a new investment serves several wordings", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Nouveau placement…");
    const name = dialog.getByRole("textbox", { name: "Nom du placement" });
    expect(name).toHaveValue("RETRAITE");
    expect(dialog.getByRole("combobox", { name: "Groupe" })).toHaveValue("Placements");
    expect(dialog.getByRole("option", { name: "À classer" })).toBeInTheDocument();
    fireEvent.change(name, { target: { value: "Retraite" } });
    choose(dialog, "Ce qu'est AMIS", "Placement : Retraite");
    await onTo(dialog, REVIEW);
    const becomes = { kind: "new_account", new_account: 0 };
    expect(lastAnswers()).toEqual({
      matches: [],
      wordings: [
        { wording: "RETRAITE", becomes },
        { wording: "AMIS", becomes },
      ],
      new_accounts: [{ name: "Retraite", account_group: "Placements" }],
    });
  });

  it("IMV-410: a long wording is cut to the longest name an account takes", async () => {
    const dialog = await asked({ ...preview, wordings: [wording("é".repeat(130))] });
    choose(dialog, `Ce qu'est ${"é".repeat(130)}`, "Nouveau placement…");
    expect(dialog.getByRole("textbox", { name: "Nom du placement" })).toHaveValue("é".repeat(100));
  });

  it("IMV-370: the fields of a new investment go once no wording has it", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Nouveau placement…");
    choose(dialog, PENSION, "Choisir…");
    expect(dialog.queryByRole("textbox", { name: "Nom du placement" })).toBeNull();
    expect(dialog.getByText("0 réponse sur 4")).toBeVisible();
  });

  it("IMV-S21, IMV-510, IMV-530: a name already used keeps the step until it changes", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Nouveau placement…");
    gateway.previewMigrationAnswers.mockResolvedValueOnce(
      failed({
        code: "new_account_refused",
        refusals: [{ new_account: 0, refusal: "name_taken" }],
      }),
    );
    fireEvent.click(dialog.getByRole("button", { name: "Continuer" }));
    expect(await dialog.findByText("Un autre compte porte déjà ce nom.")).toBeVisible();
    const name = dialog.getByRole("textbox", { name: "Nom du placement" });
    expect(name).toHaveFocus();
    fireEvent.change(name, { target: { value: "Retraite 2" } });
    expect(dialog.queryByText("Un autre compte porte déjà ce nom.")).toBeNull();
    press("Enter");
    await dialog.findByText(REVIEW);
  });

  it("IMV-S10, IMV-430, IMV-500: expenses or income have a category for each direction", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Dépenses ou revenus");
    expect(dialog.queryByRole("combobox", { name: "Catégorie des revenus" })).toBeNull();
    choose(dialog, PENSION, "Choisir…");
    choose(dialog, "Ce qu'est AMIS", "Dépenses ou revenus");
    const expenses = dialog.getByRole("combobox", { name: "Catégorie des dépenses" });
    const income = dialog.getByRole("combobox", { name: "Catégorie des revenus" });
    const names = (list: HTMLElement) =>
      within(list)
        .getAllByRole("option")
        .map((option) => option.textContent);
    expect(names(expenses)).toEqual(["Autres dépenses", "Loisirs › Sorties"]);
    expect(names(income)).toEqual(["Autres revenus", "Salaire"]);
    choose(dialog, "Catégorie des dépenses", "Loisirs › Sorties");
    await onTo(dialog, REVIEW);
    expect(lastAnswers().wordings).toEqual([
      {
        wording: "AMIS",
        becomes: { kind: "plain", outgoing_category: "Sorties", incoming_category: null },
      },
    ]);
  });

  it("IMV-330: Back from the last step keeps the answers; a folder chosen again drops them", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Dépenses ou revenus");
    await onTo(dialog, REVIEW);
    fireEvent.click(dialog.getByRole("button", { name: "Retour" }));
    expect(dialog.getByRole("combobox", { name: PENSION })).toHaveValue("plain");
    fireEvent.click(dialog.getByRole("button", { name: "Retour" }));
    fireEvent.click(dialog.getByRole("button", { name: "Parcourir…" }));
    await waitFor(() => expect(gateway.previewMigration).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(dialog.getByRole("button", { name: "Continuer" })).toBeEnabled());
    await onTo(dialog, WORDINGS);
    expect(dialog.getByRole("combobox", { name: PENSION })).toHaveValue("");
    expect(screen.getByText("0 réponse sur 4")).toBeVisible();
  });

  it("IMV-S3, IMV-040: Cancel drops the answers, and a new migration asks again", async () => {
    const dialog = await asked();
    choose(dialog, PENSION, "Dépenses ou revenus");
    fireEvent.click(dialog.getByRole("button", { name: "Annuler" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Migration…" }));
    const again = within(await screen.findByRole("dialog"));
    await browsed(again);
    await waitFor(() => expect(again.getByRole("button", { name: "Continuer" })).toBeEnabled());
    press("Enter", { ctrlKey: true });
    await again.findByText(WORDINGS);
    expect(again.getByText("0 réponse sur 4")).toBeVisible();
    expect(gateway.migrateFormerSoftware).not.toHaveBeenCalled();
  });
});
