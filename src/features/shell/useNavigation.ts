import { useCallback, useEffect, useState } from "react";
import { useDialogOpen } from "../../ui/Dialog";
import { KEEPS_SHELL_KEYS } from "../../ui/shortcuts";

/** Where the window keeps whether the owner last left the navigation open or closed. */
const STORED = "budgeo.navigation";

function storedOpen(): boolean {
  try {
    return localStorage.getItem(STORED) !== "closed";
  } catch {
    return true;
  }
}

/**
 * The navigation open or closed (SHV-230 to SHV-290): open at the first start, then as the
 * owner last set it (SHV-250); Ctrl+B, « or » change it. While `held` (an update state,
 * SHV-270) it stays open and cannot be closed; while a dialog is open, Ctrl+B does nothing
 * (SHV-280). A drag holds every key while it lasts, so Ctrl+B does not reach here then.
 */
export function useNavigation(held: boolean): { open: boolean; toggle: (() => void) | null } {
  const [open, setOpen] = useState(storedOpen);
  const dialogOpen = useDialogOpen();
  const toggle = useCallback(() => setOpen((was) => !was), []);

  useEffect(() => {
    try {
      localStorage.setItem(STORED, open ? "open" : "closed");
    } catch {
      // A window that cannot keep it starts open next time (SHV-250).
    }
  }, [open]);

  useEffect(() => {
    if (dialogOpen || held) return;
    function onKey(event: KeyboardEvent) {
      if (!event.ctrlKey || event.key.toLowerCase() !== "b") return;
      // UXC-160, UXC-410: a name typed in place, or an open menu, keeps its keys; a search
      // field or a filter does not (PYV-290, TRV-230).
      if ((event.target as HTMLElement).closest?.(KEEPS_SHELL_KEYS)) return;
      event.preventDefault();
      // A key held down toggles once.
      if (event.repeat) return;
      toggle();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, held, toggle]);

  return { open: open || held, toggle: held ? null : toggle };
}
