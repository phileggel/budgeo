import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { shownCents } from "./amounts";

type Tone = "positive" | "negative" | "neutral";

const color: Record<Tone, string> = {
  positive: "text-positive",
  negative: "text-negative",
  neutral: "",
};

/**
 * An amount in euros, rounded to the cent (UXC-335), in tabular figures. A flow (a transaction)
 * shows its sign: income in green with `+`, an expense in the text colour with `−`. A column (a
 * Debit or a Credit column, TRV-280) shows no sign: income in green, an expense in the text
 * colour. A balance shows a minus only when negative, in red. The sign and the colour are the
 * rounded value's.
 */
export function Amount({ amount, kind }: { amount: number; kind: "flow" | "column" | "balance" }) {
  const { i18n } = useTranslation();
  const euros = useMemo(
    () => new Intl.NumberFormat(i18n.language, { style: "currency", currency: "EUR" }),
    [i18n.language],
  );
  const cents = shownCents(amount);
  const magnitude = euros.format(Math.abs(cents) / 100);
  const sign = kind === "column" ? "" : cents < 0 ? "−" : kind === "flow" && cents > 0 ? "+" : "";
  const tone: Tone =
    kind === "balance" ? (cents < 0 ? "negative" : "neutral") : cents > 0 ? "positive" : "neutral";
  return (
    <span data-tone={tone} className={`font-mono whitespace-nowrap tabular-nums ${color[tone]}`}>
      {sign}
      {magnitude}
    </span>
  );
}
