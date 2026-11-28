import { useMemo } from "react";
import { useTranslation } from "react-i18next";

type Tone = "positive" | "negative" | "neutral";

const color: Record<Tone, string> = {
  positive: "text-positive",
  negative: "text-negative",
  neutral: "",
};

/**
 * An amount in euros from whole cents, in tabular figures. A flow (a transaction) shows its
 * sign: income in green with `+`, an expense in the text colour with `−`. A balance shows
 * a minus only when negative, in red.
 */
export function Amount({ cents, kind }: { cents: number; kind: "flow" | "balance" }) {
  const { i18n } = useTranslation();
  const euros = useMemo(
    () => new Intl.NumberFormat(i18n.language, { style: "currency", currency: "EUR" }),
    [i18n.language],
  );
  const magnitude = euros.format(Math.abs(cents) / 100);
  const sign = cents < 0 ? "−" : kind === "flow" && cents > 0 ? "+" : "";
  const tone: Tone =
    kind === "flow" ? (cents > 0 ? "positive" : "neutral") : cents < 0 ? "negative" : "neutral";
  return (
    <span data-tone={tone} className={`font-mono whitespace-nowrap tabular-nums ${color[tone]}`}>
      {sign}
      {magnitude}
    </span>
  );
}
