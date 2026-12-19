import { fromCents } from "./amounts";

// What several views read from what the owner types: a search text and an amount.

/** A text as PYV-180 compares it: a capital as its small letter, a letter without its accent. */
function folded(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Whether `name` holds `text`, anywhere in it, capitals and accents aside (PYV-180). */
export function holds(name: string, text: string): boolean {
  return folded(name).includes(folded(text));
}

export type AmountInput = { amount: number } | { problem: "unreadable" | "fraction" };

/**
 * Reads an amount the owner typed, in euros, with two decimals at most (ACC-015): "1 250,40",
 * "1250.40", "-12" (UXC-310, UXC-320), in the core's units. Empty is unreadable; the caller
 * decides when empty means none.
 */
export function readAmount(text: string): AmountInput {
  const compact = text.replace(/[\s  €]/g, "").replace(/−/g, "-");
  const match = /^(-?)(\d+)(?:[.,](\d+))?$/.exec(compact);
  if (!match) return { problem: "unreadable" };
  const [, sign, units, decimals = ""] = match;
  if (decimals.length > 2) return { problem: "fraction" };
  const cents = Number(units) * 100 + Number(decimals.padEnd(2, "0"));
  return { amount: fromCents(sign === "-" ? -cents : cents) };
}

/** A category as the window names it: its kind's label, then its path (CAT-130, PYV-270). */
export function kindAndPath(kind: string, path: string[]): string {
  return [kind, ...path].join(" › ");
}
