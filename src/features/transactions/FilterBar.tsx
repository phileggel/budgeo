import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import type { TransactionStatus } from "../../bindings";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { SHELL_KEYS_ACT } from "../../ui/shortcuts";
import { type Filters, type ReadField, START_FILTERS } from "./filters";

/** A text field of the bar: the field's own text, its label read aloud as it shows none. */
const FIELD =
  "h-row rounded-ui border bg-surface px-2 text-text outline-hidden focus:border-accent focus:outline-2 focus:outline-solid focus:outline-accent-soft";

const STATUSES: { status: TransactionStatus; label: string }[] = [
  { status: "entered", label: "transactions.entered" },
  { status: "cleared", label: "transactions.cleared" },
  { status: "reconciled", label: "transactions.reconciled" },
];

/**
 * The filter bar (TRV-090 to TRV-120, TRV-160, TRV-170, TRV-230): dates, payee, category,
 * amounts and transaction statuses. Each field changes the filters at once; Escape sets it back
 * (TRV-110). Once a filter is set, the count and "Clear filters".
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
    return (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key === "Escape") {
        event.preventDefault();
        change(field, START_FILTERS[field]);
        onLeave();
      } else if (event.key === "Enter") {
        event.preventDefault();
      }
    };
  }

  /** A text field; an amount's may not read what is typed (`problem`). */
  const text = (
    field: "payee" | "category" | "min" | "max",
    label: string,
    width: string,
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
        className={`${FIELD} ${width} ${field === "min" || field === "max" ? "text-right" : ""} ${problem ? "border-negative" : "border-line-strong"}`}
      />
    );
  };

  const date = (field: "from" | "to", label: string) => (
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
      className={`${FIELD} w-[104px] font-mono text-small ${problems[field] ? "border-negative" : "border-line-strong"}`}
    />
  );

  const messages = [...new Set(Object.values(problems))];
  const arrow = (
    <span aria-hidden className="text-muted">
      →
    </span>
  );

  return (
    <div
      id="transactions-filters"
      className="flex flex-col gap-2.5 border-b border-line px-5 py-2.5"
    >
      <div className="flex flex-wrap items-center gap-3">
        <span className="flex items-center gap-1.5">
          {date("from", "transactions.filterFrom")}
          {arrow}
          {date("to", "transactions.filterTo")}
        </span>
        {text("payee", "transactions.filterPayee", "w-[150px]")}
        {text("category", "transactions.filterCategory", "w-[150px]")}
        <span className="flex items-center gap-1.5">
          {text("min", "transactions.filterMinAmount", "w-[78px]", "transactions.filterMin")}
          {arrow}
          {text("max", "transactions.filterMaxAmount", "w-[78px]", "transactions.filterMax")}
        </span>
      </div>
      <div className="flex min-h-7 items-center gap-2.5">
        <fieldset
          aria-label={t("transactions.filterStatuses")}
          className="m-0 flex items-center gap-2.5 border-0 p-0"
        >
          {STATUSES.map(({ status, label }) => (
            <Checkbox
              key={status}
              id={`transactions-filter-${status}`}
              {...SHELL_KEYS_ACT}
              label={t(label)}
              checked={filters.statuses[status]}
              onChange={(e) =>
                change("statuses", { ...filters.statuses, [status]: e.target.checked })
              }
              onKeyDown={keys("statuses")}
              className="text-small"
            />
          ))}
        </fieldset>
        {messages.length > 0 && (
          <p role="alert" className="text-small text-negative">
            {messages.map((key) => t(key)).join(" ")}
          </p>
        )}
        {set && (
          <span className="ml-auto flex items-center gap-3">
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
          </span>
        )}
      </div>
    </div>
  );
}
