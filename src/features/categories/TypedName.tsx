import { X } from "lucide-react";
import type { Dispatch, SetStateAction } from "react";
import { useTranslation } from "react-i18next";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { PlainButton } from "../../ui/PlainButton";
import { KEEPS_TYPING } from "../../ui/shortcuts";
import type { Keys, Typing } from "./useCategoriesTree";

/** The name typed in place, for a new category or a renamed one (UXC-150, UXC-160). */
export function TypedName({
  typing,
  setTyping,
  once,
  keep,
  drop,
  keyNames: key,
}: {
  typing: Typing;
  setTyping: Dispatch<SetStateAction<Typing | null>>;
  once: (run: () => Promise<void>) => Promise<void>;
  keep: () => Promise<void>;
  drop: () => void;
  keyNames: Keys;
}) {
  const { t } = useTranslation();
  return (
    <span className="ml-1 flex items-center rounded-ui border border-accent bg-field ring-3 ring-ring">
      <Input
        id="categories-name"
        aria-label={t("categories.fieldName")}
        className="h-6 w-72 bg-transparent px-1.5 text-text outline-none"
        value={typing.text}
        onChange={(e) => setTyping({ ...typing, text: e.target.value })}
        onKeyDown={(e) => {
          // UXC-160: while a name is typed in place, only Enter, Escape and F1 act.
          if (e.key === "Enter") {
            e.preventDefault();
            void once(keep);
          } else if (e.key === "Escape") {
            e.preventDefault();
            drop();
          } else if (e.key === "Tab") {
            e.preventDefault();
          }
        }}
        // a name typed in place has the focus (UXC-150)
        autoFocus
      />
      <KeyTip label={t("common.dropName")} keys={[key.escape]}>
        <PlainButton
          id="categories-name-drop"
          type="button"
          aria-label={t("common.dropName")}
          {...KEEPS_TYPING}
          onMouseDown={(e) => e.preventDefault()}
          onClick={drop}
          className="grid h-6 w-6 place-items-center text-muted hover:text-text"
        >
          <X aria-hidden size={14} />
        </PlainButton>
      </KeyTip>
    </span>
  );
}
