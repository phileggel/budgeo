import { Plus } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Place } from "../../bindings";
import { KeyTip } from "../../ui/KeyTip";
import { PlainButton } from "../../ui/PlainButton";
import { INDENT } from "./CategoryRow";
import type { Row } from "./presenter";
import type { Keys } from "./useCategoriesTree";

/** The space before a row's name at `depth`: its handle, its indent and its toggle. */
function Lead({ depth }: { depth: number }) {
  return (
    <>
      <span className="w-8 shrink-0" />
      <span className={`shrink-0 ${INDENT[depth] ?? "w-[88px]"}`} />
    </>
  );
}

/** The row before the tree's row `index`: the new category's name, or the add row. */
export function ExtraRow({
  index,
  newRowAt,
  addRowAt,
  typed,
  addName,
  addPlace,
  newDepth,
  addDepth,
  current,
  startNew,
  keyNames: key,
}: {
  index: number;
  newRowAt: number;
  addRowAt: number;
  typed: ReactNode;
  addName: (place: Place | null) => string;
  addPlace: Place | null;
  /** The depth of the new category's row, and of the add row's categories. */
  newDepth: number;
  addDepth: number;
  current: Row | undefined;
  startNew: (row: Row, under: boolean) => void;
  keyNames: Keys;
}) {
  const { t } = useTranslation();
  return (
    <>
      {index === newRowAt && (
        <div className="flex h-row items-center pr-2">
          <Lead depth={newDepth} />
          {typed}
        </div>
      )}
      {index === addRowAt && (
        <div className="flex h-row items-center pr-2">
          <Lead depth={addDepth} />
          <KeyTip label={t("categories.addIn", { name: addName(addPlace) })} keys={[key.ctrl, "N"]}>
            <PlainButton
              id="categories-add"
              type="button"
              onClick={() => current && startNew(current, current.type === "kind")}
              className="ml-1 flex items-center gap-2 text-muted hover:text-text"
            >
              <span
                aria-hidden
                className="grid h-5 w-5 place-items-center rounded-full bg-accent-soft text-accent"
              >
                <Plus size={12} strokeWidth={2.5} />
              </span>
              {t("categories.addIn", { name: addName(addPlace) })}
            </PlainButton>
          </KeyTip>
        </div>
      )}
    </>
  );
}
