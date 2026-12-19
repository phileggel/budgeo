import type { ReactNode } from "react";

import { useTranslation } from "react-i18next";
import type { Place } from "../../bindings";
import { KeyTip } from "../../ui/KeyTip";
import { PlainButton } from "../../ui/PlainButton";
import type { Row } from "./presenter";
import type { Keys } from "./useCategoriesTree";

/** The row before the tree's row `index`: the new category's name, or the add row. */
export function ExtraRow({
  index,
  newRowAt,
  addRowAt,
  typed,
  addName,
  addPlace,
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
  current: Row | undefined;
  startNew: (row: Row, under: boolean) => void;
  keyNames: Keys;
}) {
  const { t } = useTranslation();
  return (
    <>
      {index === newRowAt && (
        <div className="flex h-row items-center gap-1.5 border-b border-line pr-2 pl-9">
          {typed}
        </div>
      )}
      {index === addRowAt && (
        <div className="flex h-row items-center border-b border-line pr-2 pl-9">
          <KeyTip label={t("categories.addIn", { name: addName(addPlace) })} keys={[key.ctrl, "N"]}>
            <PlainButton
              id="categories-add"
              type="button"
              onClick={() => current && startNew(current, current.type === "kind")}
              className="flex items-center gap-2 text-muted hover:text-text"
            >
              <span
                aria-hidden
                className="grid h-5 w-5 place-items-center rounded-ui border border-dashed border-line-strong"
              >
                +
              </span>
              {t("categories.addIn", { name: addName(addPlace) })}
            </PlainButton>
          </KeyTip>
        </div>
      )}
    </>
  );
}
