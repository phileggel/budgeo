import { useEffect, useRef, useSyncExternalStore } from "react";

/**
 * Marks a control that a name typed in place does not lose to: focusing it neither keeps nor
 * drops the name (UXC-500, UXC-530).
 */
export const KEEPS_TYPING = { "data-keeps-typing": "" };

/** A key and what it does where it acts (KSV-030). */
export type Shortcut = { keys: string[]; label: string };

/**
 * The keys a view or a dialog declares while it is shown: its own, in the order of its spec,
 * then the conventions' keys that act there (KSV-030).
 */
export type Shortcuts = { title: string; keys: Shortcut[]; shared?: Shortcut[] };

/** The views and dialogs shown, the last one on top. */
let shown: { owner: symbol; shortcuts: Shortcuts }[] = [];
const listeners = new Set<() => void>();

function changed() {
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Declares the keys of a view or a dialog for as long as it is shown (KSV-030). */
export function useShortcuts(shortcuts: Shortcuts) {
  const owner = useRef(Symbol("shortcuts"));
  const signature = JSON.stringify(shortcuts);

  // Its place in the stack is taken once, when it is shown: a dialog opened later stays above.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the keys change in place, below
  useEffect(() => {
    const me = owner.current;
    shown = [...shown, { owner: me, shortcuts }];
    changed();
    return () => {
      shown = shown.filter((entry) => entry.owner !== me);
      changed();
    };
  }, []);

  // A change of its keys (a language, a state) is made in place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: signature stands for shortcuts
  useEffect(() => {
    shown = shown.map((entry) =>
      entry.owner === owner.current ? { owner: entry.owner, shortcuts } : entry,
    );
    changed();
  }, [signature]);
}

/** The keys of the view or the dialog on top, the one the owner is in. */
export function useTopShortcuts(): Shortcuts | null {
  return useSyncExternalStore(
    subscribe,
    () => shown[shown.length - 1]?.shortcuts ?? null,
    () => null,
  );
}
