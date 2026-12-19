import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDialogOpen } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { PlainButton } from "../../ui/PlainButton";
import { KEEPS_SHELL_KEYS } from "../../ui/shortcuts";
import { ImportDialog } from "./ImportDialog";

/**
 * The shell's entry "Import…", above "Keyboard shortcuts", and the dialog `import` it opens,
 * as Ctrl+I does (SHV-220, IMV-010). While a dialog is open, Ctrl+I does nothing, and the
 * entry is under the dialog's veil.
 */
export function ImportEntry({ folded = false }: { folded?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const dialogOpen = useDialogOpen();

  useEffect(() => {
    if (dialogOpen || open) return;
    function onKey(event: KeyboardEvent) {
      if (!event.ctrlKey || event.key.toLowerCase() !== "i") return;
      // UXC-160, UXC-410: a name typed in place, or an open menu, keeps its keys; a search
      // field does not (PYV-290).
      if ((event.target as HTMLElement).closest?.(KEEPS_SHELL_KEYS)) return;
      event.preventDefault();
      setOpen(true);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, open]);

  return (
    <>
      {/* SHV-220, SHV-260: folded away with the navigation, Ctrl+I still opens it. */}
      {!folded && (
        <KeyTip label={t("import.entry")} keys={[t("common.keyCtrl"), "I"]} className="flex">
          <PlainButton
            id="shell-import"
            type="button"
            onClick={() => setOpen(true)}
            className="flex items-center gap-1.5 text-text hover:text-accent"
          >
            <span aria-hidden>⤓</span>
            {t("import.entry")}
          </PlainButton>
        </KeyTip>
      )}
      {open && <ImportDialog onDone={() => setOpen(false)} />}
    </>
  );
}
