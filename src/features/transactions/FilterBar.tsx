import { Calendar } from "lucide-react";
import type { KeyboardEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { SHELL_KEYS_ACT } from "../../ui/shortcuts";
import { type Filters, type ReadField, START_FILTERS } from "./filters";
import { StatusToggles } from "./StatusToggles";

/** A filled field of the bar, framed in accent while the focus is in it. */
const FRAME =
  "flex h-row items-center rounded-ui border bg-field focus-within:border-accent focus-within:ring-3 focus-within:ring-ring";

/** A field's own text inside its frame: no look of its own. */
const TEXT =
  "h-full min-w-0 bg-transparent text-text outline-none placeholder:text-muted [&::-webkit-calendar-picker-indicator]:absolute [&::-webkit-calendar-picker-indicator]:left-0 [&::-webkit-calendar-picker-indicator]:h-full [&::-webkit-calendar-picker-indicator]:w-8 [&::-webkit-calendar-picker-indicator]:opacity-0";

/**
 * The filter bar (TRV-090 to TRV-120, TRV-160, TRV-170, TRV-230): dates, payee, category,
 * amounts and transaction statuses. Each field changes the filters at once; Escape sets it back
 * (TRV-110). Once a filter is set, the count and "Clear filters" take a second line.
 */
export function FilterBar({
  filters,
  problems,
  set,
  shown,
  count,
  onChange,
  onClear,
  onLeave,
}: {
  filters: Filters;
  problems: Partial<Record<ReadField, string>>;
  set: boolean;
  shown: number;
  count: number;
  onChange: (filters: Filters) => void;
  /** TRV-120: every filter back to its starting value. */
  onClear: () => void;
  /** TRV-110: the focus goes back to the list. */
  onLeave: () => void;
}) {
  const { t } = useTranslation();

  function change<K extends keyof Filters>(field: K, value: Filters[K]) {
    onChange({ ...filters, [field]: value });
  }

  /** TRV-110, TRV-230: Escape sets the field back; Enter does nothing. */
  function keys<K extends keyof Filters>(field: K) {
    return (event: KeyboardEvent<HTMLElement>) => {
      if (event.key === "Escape") {
        event.preventDefault();
        change(field, START_FILTERS[field]);
        onLeave();
      } else if (event.key === "Enter") {
        event.preventDefault();
      }
    };
  }

  const frame = (problem: boolean, width: string, children: ReactNode) => (
    <div className={`${FRAME} ${width} ${problem ? "border-negative" : "border-transparent"}`}>
      {children}
    </div>
  );

  /** A text field; an amount's may not read what is typed (`problem`). */
  const text = (
    field: "payee" | "category" | "min" | "max",
    label: string,
    placeholder = label,
  ) => {
    const problem = field === "min" || field === "max" ? problems[field] : undefined;
    return (
      <Input
        id={`transactions-filter-${field}`}
        // TRV-230: the shell's keys keep their meaning in a filter.
        {...SHELL_KEYS_ACT}
        aria-label={t(label)}
        placeholder={t(placeholder)}
        value={filters[field]}
        onChange={(e) => change(field, e.target.value)}
        onKeyDown={keys(field)}
        aria-invalid={problem ? true : undefined}
        className={`${TEXT} w-full px-2.5`}
      />
    );
  };

  /** A date field: a calendar sign, and "From" or "To" while it is empty. */
  const date = (field: "from" | "to", label: string, empty: string) => {
    const blank = filters[field] === "";
    return (
      <span className="relative flex h-full min-w-0 flex-1 items-center">
        <Calendar
          aria-hidden
          size={14}
          className="pointer-events-none absolute left-2.5 text-muted"
        />
        <Input
          id={`transactions-filter-${field}`}
          {...SHELL_KEYS_ACT}
          type="date"
          aria-label={t(label)}
          value={/^\d{4}-\d{2}-\d{2}$/.test(filters[field]) ? filters[field] : ""}
          // A date the field cannot read leaves it empty: it is told apart, so that it says so.
          onChange={(e) => change(field, e.target.validity.badInput ? "?" : e.target.value)}
          onKeyDown={keys(field)}
          aria-invalid={problems[field] ? true : undefined}
          className={`peer relative w-full pr-2 pl-8 tabular-nums ${TEXT} ${blank ? "text-transparent focus:text-text" : ""}`}
        />
        {blank && (
          <span
            aria-hidden
            className="pointer-events-none absolute left-8 text-muted peer-focus:hidden"
          >
            {t(empty)}
          </span>
        )}
      </span>
    );
  };

  const messages = [...new Set(Object.values(problems))];

  return (
    <div id="transactions-filters" className="flex flex-col gap-2 px-4 pt-3 pb-2">
      <div className="flex flex-wrap items-center gap-2">
        {frame(
          Boolean(problems.from || problems.to),
          "w-[246px]",
          <>
            {date("from", "transactions.filterFrom", "transactions.filterFromEmpty")}
            {date("to", "transactions.filterTo", "transactions.filterToEmpty")}
          </>,
        )}
        {frame(false, "w-[110px]", text("payee", "transactions.filterPayee"))}
        {frame(false, "w-[110px]", text("category", "transactions.filterCategory"))}
        {frame(
          Boolean(problems.min || problems.max),
          "w-[131px]",
          <>
            {text("min", "transactions.filterMinAmount", "transactions.filterMin")}
            {text("max", "transactions.filterMaxAmount", "transactions.filterMax")}
          </>,
        )}
        <StatusToggles
          statuses={filters.statuses}
          onChange={(statuses) => change("statuses", statuses)}
          onKeyDown={keys("statuses")}
        />
      </div>
      {/* The second line, only while a filter is set or a field cannot be read. */}
      {(set || messages.length > 0) && (
        <div className="flex min-h-row flex-wrap items-center justify-end gap-3">
          {messages.length > 0 && (
            <p role="alert" className="mr-auto text-small text-negative">
              {messages.map((key) => t(key)).join(" ")}
            </p>
          )}
          {set && (
            <>
              <span id="transactions-count" className="text-small text-muted">
                {t("transactions.shownOf", { shown, count })}
              </span>
              <KeyTip
                label={t("transactions.clearFilters")}
                keys={[t("common.keyCtrl"), t("common.keyShift"), "F"]}
              >
                <Button id="transactions-clear-filters" onClick={onClear}>
                  {t("transactions.clearFilters")}
                </Button>
              </KeyTip>
            </>
          )}
        </div>
      )}
    </div>
  );
}
