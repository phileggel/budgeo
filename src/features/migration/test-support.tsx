import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type {
  MigrationError,
  MigrationPreview,
  MigrationResult,
  PreviewMove,
  PreviewWording,
} from "../../bindings";
import { renderWithCache } from "../../test-support";
import type { Result } from "./gateway";
import { MigrationEntry } from "./MigrationEntry";

/** What the tests of the dialog `migration` share (tests only). */
export const TITLE = "Migrer depuis MS Comptes Bancaires";
export const FOLDER = "C:\\Exports exemple";

export const ok = <T,>(data: T): Result<T> => ({ status: "ok", data });
export const failed = (error: MigrationError): Result<never> => ({ status: "error", error });

export const RESULT: MigrationResult = {
  accounts_created: 4,
  accounts_to_sort: 0,
  investments: [],
  account_groups: 2,
  categories_created: 5,
  payees_created: 30,
  transactions_created: 1200,
  transfers_created: 10,
  moves_left_plain: 0,
  refused: [],
};

export const PREVIEW: MigrationPreview = {
  account_export_count: 4,
  refused_export_count: 0,
  accounts: [
    { account_name: "Courant", transaction_count: 900 },
    { account_name: "Livret", transaction_count: 300 },
  ],
  result: RESULT,
  transfers_linked: 10,
  choices: [],
  wordings: [],
  listed_accounts: ["PEA"],
  account_groups: ["Banque", "Placements", "À classer"],
  proposed_account_group: "Placements",
  categories: [
    { name: "Sorties", kind: "expense", path: ["Loisirs", "Sorties"] },
    { name: "Autres dépenses", kind: "expense", path: ["Autres dépenses"] },
    { name: "Salaire", kind: "income", path: ["Salaire"] },
  ],
  other_expenses: "Autres dépenses",
  other_income: "Autres revenus",
  holdings: null,
};

export function wording(text: string, values: Partial<PreviewWording> = {}): PreviewWording {
  return {
    wording: text,
    transaction_count: 12,
    outgoing: -24_000_000,
    incoming: 0,
    suggestion: null,
    ...values,
  };
}

export function move(position: number, account: string, values: Partial<PreviewMove> = {}) {
  return {
    position,
    account_name: account,
    transaction_date: "2024-03-05",
    amount: 5_000_000,
    payee_name: null,
    note: null,
    ...values,
  } satisfies PreviewMove;
}

export function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
}

/** IMV-010: the dialog, opened by the shell's entry. */
export async function opened() {
  renderWithCache(<MigrationEntry />);
  fireEvent.click(screen.getByRole("button", { name: "Migration…" }));
  return within(await screen.findByRole("dialog", { name: TITLE }));
}

export type Opened = Awaited<ReturnType<typeof opened>>;

/** IMV-020: the folder chosen through "Browse…". */
export async function browsed(dialog: Opened) {
  fireEvent.click(dialog.getByRole("button", { name: "Parcourir…" }));
  await waitFor(() => expect(dialog.getByRole("textbox", { name: "Dossier" })).toHaveValue(FOLDER));
}

/** The dialog with its folder read and found whole. */
export async function found() {
  const dialog = await opened();
  await browsed(dialog);
  await waitFor(() => expect(dialog.getByRole("button", { name: "Continuer" })).toBeEnabled());
  return dialog;
}

/** "Continue", up to the step named. */
export async function onTo(dialog: Opened, step: string) {
  fireEvent.click(dialog.getByRole("button", { name: "Continuer" }));
  await dialog.findByText(step);
}

export function choose(dialog: Opened, field: string, option: string) {
  const list = dialog.getByRole("combobox", { name: field });
  const { value } = within(list).getByRole<HTMLOptionElement>("option", { name: option });
  fireEvent.change(list, { target: { value } });
}
