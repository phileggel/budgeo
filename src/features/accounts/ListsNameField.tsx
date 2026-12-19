import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { PlainButton } from "../../ui/PlainButton";
import { KEEPS_TYPING } from "../../ui/shortcuts";
import type { Typing } from "./ListsItems";

/** The name typed in place, with its "✕" that drops it (UXC-150, UXC-500). */
export function ListsNameField({
  typing,
  setTyping,
  keep,
  drop,
  escapeKey,
}: {
  typing: Typing | null;
  setTyping: (typing: Typing) => void;
  keep: () => void;
  drop: () => void;
  escapeKey: string;
}) {
  const { t } = useTranslation();
  return (
    // UXC-480: a click outside the name typed in place keeps it, as Enter does.
    <span className="flex h-[26px] flex-1 items-center rounded-ui border border-accent bg-raised ring-3 ring-ring">
      <Input
        id="accounts-lists-name"
        aria-label={t("accounts.fieldName")}
        className="h-full flex-1 bg-transparent px-1.5 outline-none"
        value={typing?.text ?? ""}
        onChange={(e) => typing && setTyping({ ...typing, text: e.target.value })}
        onKeyDown={(e) => {
          // UXC-160: Tab edits nothing and leaves nothing while a name is typed in place.
          if (e.key === "Tab") {
            e.preventDefault();
            e.stopPropagation();
          }
        }}
        onBlur={(e) => {
          // The "✕" drops it (UXC-500); the keyboard help leaves it typed (UXC-530).
          if (e.relatedTarget?.closest("[data-keeps-typing]")) return;
          keep();
        }}
        // a name typed in place has the focus (UXC-150)
        autoFocus
      />
      <KeyTip label={t("common.dropName")} keys={[escapeKey]}>
        <PlainButton
          id="accounts-lists-drop"
          type="button"
          {...KEEPS_TYPING}
          aria-label={t("common.dropName")}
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
