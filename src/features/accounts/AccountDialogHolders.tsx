import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { AccountLists } from "../../bindings";
import { Input } from "../../ui/Input";
import { byName } from "../../ui/lists";
import { PlainButton } from "../../ui/PlainButton";
import { Choice } from "./Choice";
import type { Errors } from "./useAccountDialogForm";
import { useAccountDialogHolders } from "./useAccountDialogHolders";

/** The account dialog's holders: the ones chosen, and a field that adds one (UXC-210). */
export function AccountDialogHolders({
  lists,
  holders,
  changeHolders,
  errors,
}: {
  lists: AccountLists;
  holders: string[];
  changeHolders: (next: string[]) => void;
  errors: Errors;
}) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const { holderQuery, setHolderQuery, highlight, setHighlight, holderName, others, matching } =
    useAccountDialogHolders({ lists, holders, language });
  return (
    <Choice
      label={t("accounts.fieldHolders")}
      error={errors.holder_ids}
      htmlFor="accounts-dialog-add-holder"
    >
      <div
        className={`relative flex min-h-row flex-wrap items-center gap-1.5 rounded-ui border bg-field px-1.5 focus-within:border-accent focus-within:ring-3 focus-within:ring-ring ${errors.holder_ids ? "border-negative" : "border-transparent"}`}
      >
        {byName(
          holders.map((id) => ({ id, name: holderName(id) })),
          language,
        ).map(({ id, name: holder }) => (
          <span
            key={id}
            className="flex h-6 items-center gap-1 rounded-ui bg-raised pr-1 pl-2 text-small"
          >
            {holder}{" "}
            <PlainButton
              id={`accounts-dialog-remove-holder-${id}`}
              type="button"
              aria-label={t("accounts.removeHolder", { name: holder })}
              onClick={() => changeHolders(holders.filter((h) => h !== id))}
              className="grid h-4 w-4 place-items-center rounded-full text-muted hover:text-text"
            >
              <X aria-hidden size={12} />
            </PlainButton>
          </span>
        ))}
        <Input
          id="accounts-dialog-add-holder"
          role="combobox"
          aria-expanded={holderQuery !== "" && matching.length > 0}
          aria-controls="accounts-dialog-holder-choices"
          aria-activedescendant={
            matching[highlight]
              ? `accounts-dialog-holder-${matching[highlight].holder_id}`
              : undefined
          }
          aria-label={t("accounts.addHolder")}
          aria-invalid={errors.holder_ids ? true : undefined}
          className="h-6 min-w-16 flex-1 bg-transparent px-1 outline-hidden placeholder:text-muted"
          placeholder={others.length > 0 ? t("accounts.addHolderHint") : ""}
          value={holderQuery}
          onChange={(e) => {
            setHolderQuery(e.target.value);
            setHighlight(0);
          }}
          onKeyDown={(e) => {
            // UXC-210: typing narrows the choices, Enter adds the one highlighted.
            if (e.key === "Enter" && !e.ctrlKey) {
              e.preventDefault();
              e.stopPropagation();
              const chosen = matching[highlight];
              if (chosen) {
                changeHolders([...holders, chosen.holder_id]);
                setHolderQuery("");
                setHighlight(0);
              }
            } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              const step = e.key === "ArrowDown" ? 1 : -1;
              setHighlight((at) => Math.max(0, Math.min(matching.length - 1, at + step)));
            } else if (e.key === "Backspace" && holderQuery === "" && holders.length > 0) {
              // UXC-220: Backspace in the empty field removes the last holder added.
              changeHolders(holders.slice(0, -1));
            }
          }}
        />
        {holderQuery !== "" && matching.length > 0 && (
          <div
            id="accounts-dialog-holder-choices"
            role="listbox"
            className="absolute top-full left-0 z-20 mt-1 w-full rounded-ui border border-line bg-raised p-1 shadow-lg"
          >
            {matching.map((holder, index) => (
              // UXC-490: a click on a choice adds it, as Enter does.
              <div
                key={holder.holder_id}
                id={`accounts-dialog-holder-${holder.holder_id}`}
                role="option"
                aria-selected={index === highlight}
                tabIndex={-1}
                onMouseDown={(e) => e.preventDefault()}
                onMouseEnter={() => setHighlight(index)}
                onClick={() => {
                  changeHolders([...holders, holder.holder_id]);
                  setHolderQuery("");
                  setHighlight(0);
                }}
                onKeyDown={() => {}}
                className={`flex h-row cursor-default items-center rounded-ui px-2 ${index === highlight ? "bg-accent-soft" : ""}`}
              >
                {holder.name}
              </div>
            ))}
          </div>
        )}
      </div>
    </Choice>
  );
}
