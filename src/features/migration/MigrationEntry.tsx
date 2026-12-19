import { Download } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { PlainButton } from "../../ui/PlainButton";
import { MigrationDialog } from "./MigrationDialog";

/**
 * The shell's entry "Migration…", above "Keyboard shortcuts", and the dialog `migration` it opens
 * (SHV-220, IMV-010). No key opens it, and it goes with the navigation; while a dialog is open,
 * it is under the dialog's veil.
 */
export function MigrationEntry({ folded = false }: { folded?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <>
      {!folded && (
        <PlainButton
          id="shell-migration"
          type="button"
          onClick={() => setOpen(true)}
          className="flex h-6 items-center gap-2.5 px-0.5 text-ui text-muted hover:text-text"
        >
          <Download aria-hidden size={16} />
          {t("migration.entry")}
        </PlainButton>
      )}
      {open && <MigrationDialog onDone={() => setOpen(false)} />}
    </>
  );
}
