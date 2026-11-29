import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

/** How many dialogs are open, and who wants to know when that changes. */
let openDialogs = 0;
const listeners = new Set<() => void>();

function changeOpenDialogs(by: number) {
  openDialogs += by;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Whether a dialog is open anywhere in the window (SHV-180 waits for none). */
export function useDialogOpen(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => openDialogs > 0,
    () => false,
  );
}

/** How wide a dialog is: a question, a form, or a form of two panes. */
export type DialogSize = "medium" | "large" | "wide";

const widths: Record<DialogSize, string> = {
  medium: "w-[440px]",
  large: "w-[620px]",
  wide: "w-[720px]",
};

/** A modal dialog over its view: a title, a body and a row of actions. */
export function Dialog({
  title,
  children,
  actions,
  onKeyDown,
  size = "medium",
  id,
}: {
  title: string;
  children: ReactNode;
  actions: ReactNode;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  size?: DialogSize;
  id?: string;
}) {
  const titleId = useId();
  const panel = useRef<HTMLDivElement>(null);
  // Read while the dialog first renders, before a field of it takes the focus (UXC-010):
  // an effect would run after, and find that field instead (UXC-030).
  const [opener] = useState(() => document.activeElement as HTMLElement | null);

  // The window knows a dialog is open for as long as this one is shown.
  useEffect(() => {
    changeOpenDialogs(1);
    return () => changeOpenDialogs(-1);
  }, []);

  // The focus stays in the dialog, and goes back where it was when the dialog closes.
  useEffect(() => {
    const shown = panel.current;
    if (!shown?.contains(document.activeElement)) shown?.focus();
    // A focused element that goes away (a name typed in place, a choice) leaves the focus
    // nowhere: it comes back to the dialog, so its keys keep working.
    const lost = new MutationObserver(() => {
      if (document.activeElement === document.body) panel.current?.focus();
    });
    if (shown) lost.observe(shown, { childList: true, subtree: true });
    return () => {
      lost.disconnect();
      // Only once the dialog has left the page: StrictMode's rehearsal of an unmount keeps it
      // there, and must not take the focus from its field (UXC-010).
      if (!shown?.isConnected) opener?.focus?.();
    };
  }, [opener]);

  function keep(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Tab" && panel.current) {
      const focusable = Array.from(
        panel.current.querySelectorAll<HTMLElement>(
          "button:not([disabled]), input, select, textarea, [tabindex]:not([tabindex='-1'])",
        ),
      );
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last?.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first?.focus();
      }
    }
    onKeyDown?.(event);
  }

  return (
    <div className="fixed inset-0 z-10 grid place-items-center bg-scrim">
      <div
        id={id}
        ref={panel}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onKeyDown={keep}
        className={`${widths[size]} rounded-ui border border-line-strong bg-surface text-text shadow-xl`}
      >
        <h2 id={titleId} className="border-b border-line px-4 py-3 text-[15px] font-semibold">
          {title}
        </h2>
        <div className="flex flex-col gap-3 px-4 py-4">{children}</div>
        <div className="flex items-center justify-end gap-2 border-t border-line px-4 py-3">
          {actions}
        </div>
      </div>
    </div>
  );
}
