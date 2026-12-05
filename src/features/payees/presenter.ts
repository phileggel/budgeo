import type { PayeeRefusal, PayeeSummary, PayeesError } from "../../bindings";
import { byName } from "../shared/lists";
import { holds } from "../shared/text";

/** The payees the search shows, in the order of UXC-140 (PYV-110, PYV-180). */
export function shownPayees(
  payees: PayeeSummary[],
  text: string,
  language: string,
): PayeeSummary[] {
  return byName(payees, language).filter((payee) => holds(payee.name, text));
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
