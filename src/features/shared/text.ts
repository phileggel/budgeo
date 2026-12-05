// What several views read from what the owner types: a search text and an amount.

/** A text as PYV-180 compares it: a capital as its small letter, a letter without its accent. */
function folded(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Whether `name` holds `text`, anywhere in it, capitals and accents aside (PYV-180). */
export function holds(name: string, text: string): boolean {
  return folded(name).includes(folded(text));
}

export type AmountInput = { cents: number } | { problem: "unreadable" | "fraction" };

/**
 * Reads an amount the owner typed, in euros, as whole cents: "1 250,40", "1250.40",
 * "-12" (UXC-310, UXC-320). Empty is unreadable; the caller decides when empty means none.
 */
export function readAmount(text: string): AmountInput {
  const compact = text.replace(/[\s  €]/g, "").replace(/−/g, "-");
  const match = /^(-?)(\d+)(?:[.,](\d+))?$/.exec(compact);
  if (!match) return { problem: "unreadable" };
  const [, sign, units, decimals = ""] = match;
  if (decimals.length > 2) return { problem: "fraction" };
  const cents = Number(units) * 100 + Number(decimals.padEnd(2, "0"));
  return { cents: sign === "-" ? -cents : cents };
}
