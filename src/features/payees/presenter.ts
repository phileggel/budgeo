import type {
  CategoryId,
  CategoryKind,
  CategoryNode,
  PayeeRefusal,
  PayeeSummary,
  PayeesError,
} from "../../bindings";
import { byName } from "../shared/lists";

/** A text as PYV-180 compares it: a capital as its small letter, a letter without its accent. */
function folded(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Whether `name` holds `text`, anywhere in it, capitals and accents aside (PYV-180). */
export function holds(name: string, text: string): boolean {
  return folded(name).includes(folded(text));
}

/** The payees the search shows, in the order of UXC-140 (PYV-110, PYV-180). */
export function shownPayees(
  payees: PayeeSummary[],
  text: string,
  language: string,
): PayeeSummary[] {
  return byName(payees, language).filter((payee) => holds(payee.name, text));
}

/** A category the field "Default category" offers, with its path (PYV-270). */
export type CategoryChoice = { id: CategoryId; path: string };

const KINDS: CategoryKind[] = ["income", "expense"];

/**
 * Every category, of both kinds and at every level, in the order of the category tree (its
 * kinds, then each category before those it holds, by position), each with its path (PYV-270).
 */
export function categoryChoices(
  nodes: CategoryNode[],
  kinds: Record<CategoryKind, string>,
): CategoryChoice[] {
  const choices: CategoryChoice[] = [];
  const walk = (kind: CategoryKind, group: string | null, path: string) => {
    const children = nodes
      .filter((n) => n.kind === kind && (n.category_group_id ?? null) === group)
      .sort((a, b) => a.position - b.position);
    for (const child of children) {
      const own = `${path} › ${child.name}`;
      choices.push({ id: child.category_id, path: own });
      walk(kind, child.category_id, own);
    }
  };
  for (const kind of KINDS) walk(kind, null, kinds[kind]);
  return choices;
}

/** The field of the payee dialog a value belongs to. */
export type PayeeField = "name" | "default_category_id" | "note";

function refusalField(refusal: PayeeRefusal): PayeeField {
  switch (refusal) {
    case "name_empty":
    case "name_too_long":
    case "name_taken":
      return "name";
    case "default_category_unknown":
      return "default_category_id";
    case "note_too_long":
      return "note";
  }
}

function refusalMessage(refusal: PayeeRefusal): string {
  switch (refusal) {
    case "name_empty":
      return "conventions.nameEmpty";
    case "name_too_long":
      return "conventions.nameTooLong";
    case "name_taken":
      return "payees.nameTaken";
    case "note_too_long":
      return "payees.noteTooLong";
    case "default_category_unknown":
      return "conventions.changeFailed";
  }
}

/**
 * The message keys of a refused payee, by field (PYV-200, PYV-260, UXC-290, UXC-300); none
 * when the failure is not a refusal (UXC-280).
 */
export function payeeRefusals(error: PayeesError): Partial<Record<PayeeField, string>> | null {
  if (error.code !== "refused") return null;
  const messages: Partial<Record<PayeeField, string>> = {};
  for (const refusal of error.refusals) {
    messages[refusalField(refusal)] ??= refusalMessage(refusal);
  }
  // A refusal with no value refused is no refusal the form can show: UXC-280 then.
  return Object.keys(messages).length > 0 ? messages : null;
}

/** A change refused: its message key and values (PYV-210, UXC-280). */
export type PayeeFailure = { key: string; values?: Record<string, string | number> };

/** Why a payee was not deleted (PYV-210), or UXC-280 for any other failure. */
export function deleteFailure(error: PayeesError, name: string): PayeeFailure {
  if (error.code === "has_transactions") {
    return { key: "payees.hasTransactions", values: { name, count: error.transaction_count } };
  }
  return { key: "conventions.changeFailed" };
}
