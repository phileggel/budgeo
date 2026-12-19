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
 * An amount in euros, rounded to the cent (UXC-335), in tabular figures, its cents and its
 * currency lighter than its euros. A flow (a transaction)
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
  const parts = euros.formatToParts(Math.abs(cents) / 100);
  const split = parts.findIndex((part) => part.type === "decimal");
  const whole = (split < 0 ? parts : parts.slice(0, split)).map((part) => part.value).join("");
  const rest =
    split < 0
      ? ""
      : parts
          .slice(split)
          .map((part) => part.value)
          .join("");
  const sign = kind === "column" ? "" : cents < 0 ? "−" : kind === "flow" && cents > 0 ? "+" : "";
  const tone: Tone =
    kind === "balance" ? (cents < 0 ? "negative" : "neutral") : cents > 0 ? "positive" : "neutral";
  return (
    <span data-tone={tone} className={`whitespace-nowrap tabular-nums ${color[tone]}`}>
      {sign}
      {whole}
      {rest && <span className="opacity-60">{rest}</span>}
    </span>
  );
}
