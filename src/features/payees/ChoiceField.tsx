import { ChevronDown } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { Input } from "../../ui/Input";
import { holds } from "../../ui/text";

/** A choice the field offers: its identity and what the owner reads. */
export type Choice = { id: string; label: string };

/**
 * A labelled one-line field that chooses one item of a list (UXC-200, UXC-490): Up and Down
 * choose the item before or after, typing narrows the items to those whose label holds what is
 * typed (PYV-180) and chooses the first of them, a click on an item chooses it. `none`, when
 * given, is the first choice, meaning none. Enter and Escape are left to the dialog.
 */
export function ChoiceField({
  id,
  label,
  choices,
  none,
  value,
  onChange,
  error,
  autoFocus,
}: {
  id: string;
  label: string;
  choices: Choice[];
  none?: string;
  value: string | null;
  onChange: (id: string | null) => void;
  error?: string;
  /** UXC-010: the first field of its dialog. */
  autoFocus?: boolean;
}) {
  // What is typed to narrow the choices; null while nothing is typed.
  const [query, setQuery] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const all: { id: string | null; label: string }[] = none
    ? [{ id: null, label: none }, ...choices]
    : choices;
  const shown = query === null || query === "" ? all : choices.filter((c) => holds(c.label, query));
  const chosen = all.find((c) => c.id === value);
  const listId = `${id}-choices`;
  const optionId = (choice: { id: string | null }) => `${id}-choice-${choice.id ?? "none"}`;
  const errorId = `${id}-error`;

  function choose(next: string | null) {
    onChange(next);
    setQuery(null);
    setOpen(false);
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    // UXC-200: Up and Down choose the choice before or after, among those shown.
    event.preventDefault();
    if (shown.length === 0) return;
    const index = shown.findIndex((c) => c.id === value);
    const next =
      index === -1
        ? 0
        : event.key === "ArrowDown"
          ? Math.min(shown.length - 1, index + 1)
          : Math.max(0, index - 1);
    onChange(shown[next].id);
  }

  return (
    <div>
      <label htmlFor={id} className="mb-1 block text-small font-medium">
        {label}
      </label>
      <div className="relative">
        <Input
          id={id}
          role="combobox"
          autoComplete="off"
          // a dialog opens on its first field (UXC-010)
          autoFocus={autoFocus}
          aria-expanded={open && shown.length > 0}
          aria-controls={open ? listId : undefined}
          aria-activedescendant={open && chosen ? optionId(chosen) : undefined}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          value={query ?? chosen?.label ?? ""}
          onFocus={(event) => event.target.select()}
          onClick={() => setOpen((was) => !was)}
          onBlur={() => {
            setQuery(null);
            setOpen(false);
          }}
          onChange={(event) => {
            const text = event.target.value;
            setQuery(text);
            setOpen(true);
            // What is typed chooses the first choice it finds, or none.
            onChange(text === "" ? null : (choices.find((c) => holds(c.label, text))?.id ?? null));
          }}
          onKeyDown={onKeyDown}
          className={`h-row w-full rounded-ui border bg-field pr-8 pl-2.5 text-text outline-none focus:border-accent focus:ring-3 focus:ring-ring ${error ? "border-negative" : "border-transparent"}`}
        />
        <ChevronDown
          aria-hidden
          size={16}
          className="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-muted"
        />
        {open && shown.length > 0 && (
          <div
            id={listId}
            role="listbox"
            aria-label={label}
            className="absolute top-full left-0 z-20 mt-1 max-h-56 w-full overflow-auto rounded-ui border border-line-strong bg-raised p-1 shadow-lg"
          >
            {shown.map((choice) => (
              // UXC-490: a click on a choice chooses it.
              <div
                key={choice.id ?? "none"}
                id={optionId(choice)}
                role="option"
                aria-selected={choice.id === value}
                tabIndex={-1}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => choose(choice.id)}
                // The keys are the field's own.
                onKeyDown={() => {}}
                className={`flex h-[30px] cursor-default items-center rounded-ui px-2 ${choice.id === value ? "bg-accent-soft" : "hover:bg-surface-2"}`}
              >
                {choice.label}
              </div>
            ))}
          </div>
        )}
      </div>
      {error && (
        <p id={errorId} className="mt-1 text-small text-negative">
          {error}
        </p>
      )}
    </div>
  );
}
