import { Landmark, Shapes, Users } from "lucide-react";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useDialogOpen } from "../ui/Dialog";
import { KeyTip } from "../ui/KeyTip";
import { PlainButton } from "../ui/PlainButton";
import { KEEPS_SHELL_KEYS } from "../ui/shortcuts";

/** The views the navigation lists, in order, each with its key (SHV-200). */
export const VIEWS = [
  {
    id: "accounts",
    label: "shell.accounts",
    key: "1",
    codes: ["Digit1", "Numpad1"],
    Icon: Landmark,
  },
  {
    id: "categories",
    label: "shell.categories",
    key: "2",
    codes: ["Digit2", "Numpad2"],
    Icon: Shapes,
  },
  { id: "payees", label: "shell.payees", key: "3", codes: ["Digit3", "Numpad3"], Icon: Users },
] as const;

export type ViewId = (typeof VIEWS)[number]["id"];

/**
 * The shell's navigation (SHV-200): Ctrl+1 to Ctrl+3, or a click on an entry, shows its view;
 * while a dialog is open the keys do nothing, and on the view shown nothing changes. Folded,
 * it shows no entry and keeps its keys (SHV-260).
 */
export function Navigation({
  shown,
  onShow,
  folded = false,
}: {
  shown: ViewId;
  onShow: (view: ViewId) => void;
  folded?: boolean;
}) {
  const { t } = useTranslation();
  const dialogOpen = useDialogOpen();
  const ctrl = t("common.keyCtrl");

  useEffect(() => {
    if (dialogOpen) return;
    function onKey(event: KeyboardEvent) {
      if (!event.ctrlKey) return;
      // UXC-160, UXC-410: a name typed in place, or an open menu, keeps its keys; a search
      // field does not (PYV-290).
      if ((event.target as HTMLElement).closest?.(KEEPS_SHELL_KEYS)) return;
      // The key's place, not its character: on an AZERTY keyboard, Ctrl+1 types "&".
      const view = VIEWS.find((v) => (v.codes as readonly string[]).includes(event.code));
      if (!view) return;
      event.preventDefault();
      onShow(view.id);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dialogOpen, onShow]);

  if (folded) return null;
  return (
    <nav aria-label={t("shell.navigation")} className="flex flex-col gap-0.5">
      {VIEWS.map((view) => {
        const on = view.id === shown;
        return (
          <KeyTip key={view.id} label={t(view.label)} keys={[ctrl, view.key]} className="flex">
            <PlainButton
              id={`shell-nav-${view.id}`}
              type="button"
              aria-current={on ? "page" : undefined}
              onClick={() => onShow(view.id)}
              className={`flex h-row w-full items-center gap-2.5 rounded-ui px-2.5 text-left ${on ? "bg-nav font-semibold text-on-nav" : "text-text hover:bg-bg-hover"}`}
            >
              <view.Icon aria-hidden size={16} />
              {t(view.label)}
            </PlainButton>
          </KeyTip>
        );
      })}
    </nav>
  );
}
