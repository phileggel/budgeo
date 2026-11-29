import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { swallowNextClick } from "./clicks";
import { Kbd } from "./Kbd";

/** One action of an item's menu, with its key (UXC-390). */
export type MenuAction = {
  id: string;
  label: string;
  keys: string[];
  /** Its key would do nothing on this item: shown, and cannot be chosen (UXC-390). */
  disabled?: boolean;
  danger?: boolean;
  choose: () => void;
};

export type MenuEntry = MenuAction | "separator";

const chosen = (entry: MenuEntry): entry is MenuAction => entry !== "separator" && !entry.disabled;

/**
 * An item's menu, opened at a point of the window (UXC-380 to UXC-420). It holds the keys while
 * it is open: Up and Down highlight, Enter chooses, Escape closes, no other key acts.
 */
export function Menu({
  id,
  label,
  entries,
  at,
  onClose,
}: {
  id: string;
  /** What the menu acts on, for assistive technologies. */
  label: string;
  entries: MenuEntry[];
  at: { x: number; y: number };
  onClose: () => void;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const actions = entries.filter(chosen);
  const [highlighted, setHighlighted] = useState(actions[0]?.id ?? null);
  const [place, setPlace] = useState(at);

  // The menu stays inside the window: it opens upward or leftward when it would overflow.
  useLayoutEffect(() => {
    const rect = panel.current?.getBoundingClientRect();
    if (!rect) return;
    setPlace({
      x: Math.max(4, Math.min(at.x, window.innerWidth - rect.width - 4)),
      y: at.y + rect.height > window.innerHeight - 4 ? Math.max(4, at.y - rect.height) : at.y,
    });
  }, [at]);

  useEffect(() => {
    panel.current?.focus();
  }, []);

  // UXC-420: a click outside closes the menu and does nothing else; a right-click on another
  // item goes on to open that item's menu (UXC-380).
  useEffect(() => {
    // On the pointer's press, before a drag handle or a row reads it.
    function down(event: PointerEvent) {
      if (panel.current?.contains(event.target as Node)) return;
      onClose();
      if (event.button === 0) {
        event.preventDefault();
        event.stopPropagation();
        swallowNextClick();
      }
    }
    window.addEventListener("pointerdown", down, true);
    return () => window.removeEventListener("pointerdown", down, true);
  }, [onClose]);

  function choose(action: MenuAction) {
    onClose();
    action.choose();
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    // UXC-410: no other key acts while a menu is open.
    event.preventDefault();
    event.stopPropagation();
    const index = actions.findIndex((action) => action.id === highlighted);
    if (event.key === "ArrowDown") {
      setHighlighted(actions[Math.min(actions.length - 1, index + 1)]?.id ?? null);
    } else if (event.key === "ArrowUp") {
      setHighlighted(actions[Math.max(0, index - 1)]?.id ?? null);
    } else if (event.key === "Enter") {
      const action = actions[index];
      if (action) choose(action);
    } else if (event.key === "Escape") {
      onClose();
    }
  }

  return (
    <div
      id={id}
      ref={panel}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onKeyDown={onKeyDown}
      style={{ left: place.x, top: place.y }}
      className="fixed z-30 w-60 rounded-ui border border-line-strong bg-surface py-1 text-text shadow-xl outline-none"
    >
      {entries.map((entry, index) =>
        entry === "separator" ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: separators have no identity
          <hr key={`separator-${index}`} className="my-1 border-0 border-t border-line" />
        ) : (
          <button
            key={entry.id}
            id={`${id}-${entry.id}`}
            type="button"
            role="menuitem"
            tabIndex={-1}
            aria-disabled={entry.disabled || undefined}
            onMouseEnter={() => chosen(entry) && setHighlighted(entry.id)}
            onClick={() => chosen(entry) && choose(entry)}
            className={`flex h-7 w-full items-center justify-between gap-3 px-3 text-left ${entry.id === highlighted ? "bg-accent-soft" : ""} ${entry.danger ? "text-negative" : ""} ${entry.disabled ? "opacity-40" : "cursor-default"}`}
          >
            <span>{entry.label}</span>
            <span className="flex gap-0.5">
              {entry.keys.map((key) => (
                <Kbd key={key}>{key}</Kbd>
              ))}
            </span>
          </button>
        ),
      )}
    </div>
  );
}
