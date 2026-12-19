import { Keyboard } from "lucide-react";
import { type KeyboardEvent, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Kbd } from "../ui/Kbd";
import { KeyTip } from "../ui/KeyTip";
import { PlainButton } from "../ui/PlainButton";
import { KEEPS_TYPING, type Shortcut, useTopShortcuts } from "../ui/shortcuts";
import { VIEWS } from "./Navigation";

/**
 * The shell's entry "Keyboard shortcuts" and the dialog `shortcuts` it opens, as F1 does
 * (SHV-210, UXC-530, KSV). The entry stays above an open dialog's veil.
 */
export function KeyboardHelp({
  folded = false,
  navigationKey = null,
}: {
  /** Folded away with the navigation: F1 still opens it (SHV-260). */
  folded?: boolean;
  /** What Ctrl+B does where the owner is, or none when it does nothing (SHV-290). */
  navigationKey?: string | null;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);

  // UXC-530: F1 opens it over the view or the dialog shown; F1 again closes it (KSV-020). A menu
  // or a drag holds the keys while it lasts, so F1 does not reach here then.
  useEffect(() => {
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key !== "F1") return;
      event.preventDefault();
      if (event.repeat) return;
      setOpen((was) => !was);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <>
      {!folded && (
        <KeyTip label={t("shell.shortcuts")} keys={["F1"]} className="relative z-20">
          <PlainButton
            id="shell-shortcuts"
            type="button"
            {...KEEPS_TYPING}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => setOpen((was) => !was)}
            className="flex h-6 items-center gap-2.5 px-0.5 text-ui text-muted hover:text-text"
          >
            <Keyboard aria-hidden size={16} />
            {t("shell.shortcuts")}
          </PlainButton>
        </KeyTip>
      )}
      {/* KSV-010: drawn last in the page, so over a dialog already open. */}
      {open &&
        createPortal(
          <ShortcutsDialog navigationKey={navigationKey} onDone={() => setOpen(false)} />,
          document.body,
        )}
    </>
  );
}

/** The dialog `shortcuts`: the keys where the owner is, then the shell's (KSV-030). */
function ShortcutsDialog({
  navigationKey,
  onDone,
}: {
  navigationKey: string | null;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const top = useTopShortcuts();
  const ctrl = t("common.keyCtrl");
  const everywhere: Shortcut[] = [
    ...VIEWS.map((view) => ({ keys: [ctrl, view.key], label: t(view.label) })),
    { keys: [ctrl, "I"], label: t("migration.entry") },
    { keys: ["F1"], label: t("shell.shortcuts") },
    ...(navigationKey ? [{ keys: [ctrl, "B"], label: navigationKey }] : []),
  ];

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onDone();
    }
  }

  const section = (id: string, title: string, keys: Shortcut[]) => (
    <section id={id}>
      <h3 className="mb-2 font-semibold">{title}</h3>
      <ul className="flex flex-col gap-1.5">
        {keys.map((shortcut) => (
          <li key={shortcut.label} className="flex items-center justify-between gap-3">
            <span>{shortcut.label}</span>
            <span className="flex gap-0.5">
              {shortcut.keys.map((key) => (
                <Kbd key={key}>{key}</Kbd>
              ))}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );

  return (
    <Dialog
      id="shell-shortcuts-dialog"
      title={t("shell.shortcuts")}
      size="large"
      onKeyDown={onKeyDown}
      actions={
        <KeyTip label={t("common.done")} keys={[t("common.keyEscape")]}>
          {/* UXC-010: a dialog with no field opens on its main action. */}
          <Button id="shell-shortcuts-done" onClick={onDone} autoFocus {...KEEPS_TYPING}>
            {t("common.done")}
          </Button>
        </KeyTip>
      }
    >
      <div className="grid grid-cols-2 gap-6">
        {top && section("shell-shortcuts-here", top.title, top.keys)}
        {top?.shared?.length
          ? section("shell-shortcuts-shared", t("shell.shortcutsShared"), top.shared)
          : null}
        {section("shell-shortcuts-everywhere", t("shell.shortcutsEverywhere"), everywhere)}
      </div>
    </Dialog>
  );
}
