import type { MouseEvent } from "react";

/**
 * The "…" mark of an item, shown on the selected item and on the one under the pointer (the
 * row carries the class `group`); a click opens the item's menu (UXC-370, UXC-380).
 */
export function MoreMark({
  id,
  label,
  selected,
  open,
  onOpen,
}: {
  id?: string;
  label: string;
  selected: boolean;
  open: boolean;
  onOpen: (event: MouseEvent<HTMLButtonElement>) => void;
}) {
  return (
    <button
      id={id}
      type="button"
      tabIndex={-1}
      aria-label={label}
      aria-haspopup="menu"
      aria-expanded={open}
      onClick={(event) => {
        event.stopPropagation();
        onOpen(event);
      }}
      onDoubleClick={(event) => event.stopPropagation()}
      className={`grid h-6 w-6 place-items-center rounded-ui border text-muted hover:border-line-strong ${open ? "border-line-strong bg-surface-2 text-text" : "border-transparent"} ${selected || open ? "" : "invisible group-hover:visible"}`}
    >
      ⋯
    </button>
  );
}
