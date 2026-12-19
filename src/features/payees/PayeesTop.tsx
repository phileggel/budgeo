import { Plus, Search } from "lucide-react";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import { Band } from "../../ui/Band";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { SHELL_KEYS_ACT } from "../../ui/shortcuts";

/** The top of the list (PYV): the band with the count, then "New payee" and the search. */
export function PayeesTop({
  count,
  ctrl,
  searchField,
  text,
  setText,
  startNew,
}: {
  /** How many payees are shown, or null while there are none (PYV-250). */
  count: number | null;
  ctrl: string;
  searchField: RefObject<HTMLInputElement | null>;
  text: string;
  setText: (text: string) => void;
  startNew: () => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <Band
        title={t("payees.title")}
        aside={
          // PYV-250: how many there are, or how many the search shows.
          count !== null && <span id="payees-count">{t("payees.count", { count })}</span>
        }
      />
      <div className="flex items-center gap-2 px-4 pt-3 pb-2">
        <KeyTip label={t("payees.newPayee")} keys={[ctrl, "N"]}>
          <Button id="payees-new" variant="primary" onClick={startNew}>
            <Plus aria-hidden size={16} />
            {t("payees.newPayee")}
          </Button>
        </KeyTip>
        <KeyTip label={t("payees.search")} keys={[ctrl, "F"]} className="ml-auto">
          <Search
            aria-hidden
            size={14}
            className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-muted"
          />
          <Input
            ref={searchField}
            id="payees-search"
            type="search"
            aria-label={t("payees.search")}
            placeholder={t("payees.search")}
            autoComplete="off"
            spellCheck={false}
            {...SHELL_KEYS_ACT}
            value={text}
            onChange={(event) => setText(event.target.value)}
            className="h-row w-[260px] rounded-ui border border-transparent bg-field pr-2.5 pl-8 text-text outline-none placeholder:text-muted focus:border-accent focus:ring-3 focus:ring-ring"
          />
        </KeyTip>
      </div>
    </>
  );
}
