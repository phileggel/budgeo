import { PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { MigrationEntry } from "../features/migration/MigrationEntry";
import { IconButton } from "../ui/IconButton";
import { KeyTip } from "../ui/KeyTip";
import { KeyboardHelp } from "./KeyboardHelp";
import { Navigation, type ViewId } from "./Navigation";
import { NewerVersion } from "./NewerVersion";
import { useAppInfo } from "./useAppInfo";
import { useNavigation } from "./useNavigation";

/**
 * The view `shell`: the window's frame and its navigation (SHV-200), around the view the
 * router shows; `shown` is the navigation's entry marked, Accounts for `transactions`.
 */
export function Shell({
  shown,
  onShow,
  children,
}: {
  shown: ViewId;
  onShow: (view: ViewId) => void;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const { info, failed } = useAppInfo();
  // SHV-270: an update state holds the navigation open.
  const [updating, setUpdating] = useState(false);
  const navigation = useNavigation(updating);
  const folded = !navigation.open;
  const ctrlB = [t("common.keyCtrl"), "B"];
  // SHV-290: what Ctrl+B does there, or nothing while an update state holds it.
  const navigationKey = navigation.toggle
    ? t(folded ? "shell.openNavigation" : "shell.closeNavigation")
    : null;

  // #115: the window never scrolls; its one row is the window's height, and a view taller
  // than it scrolls inside `main`, the navigation staying in place. Closed, the navigation
  // is a rail and the view takes the width it frees (SHV-230).
  return (
    <div
      className={`grid h-screen ${folded ? "grid-cols-[48px_1fr]" : "grid-cols-[216px_1fr]"} grid-rows-[minmax(0,1fr)] bg-bg text-text`}
    >
      <aside
        className={`flex min-h-0 flex-col overflow-y-auto py-3.5 ${folded ? "items-center" : "px-2"}`}
      >
        {folded ? (
          <KeyTip label={t("shell.openNavigation")} keys={ctrlB} className="flex">
            <IconButton
              id="shell-navigation-open"
              aria-label={t("shell.openNavigation")}
              onClick={navigation.toggle ?? undefined}
            >
              <PanelLeftOpen aria-hidden size={16} />
            </IconButton>
          </KeyTip>
        ) : (
          <div className="flex items-center justify-between px-2 pb-3">
            <p className="text-subheading font-bold">{t("app.title")}</p>
            {/* SHV-270: while an update state holds the navigation, « does nothing. */}
            <KeyTip label={t("shell.closeNavigation")} keys={ctrlB} className="flex">
              <IconButton
                id="shell-navigation-close"
                aria-label={t("shell.closeNavigation")}
                disabled={!navigation.toggle}
                onClick={navigation.toggle ?? undefined}
              >
                <PanelLeftClose aria-hidden size={16} />
              </IconButton>
            </KeyTip>
          </div>
        )}
        <Navigation shown={shown} onShow={onShow} folded={folded} />
        <div className={`mt-auto flex flex-col gap-2 text-xs text-muted ${folded ? "" : "px-2"}`}>
          <MigrationEntry folded={folded} />
          <KeyboardHelp folded={folded} navigationKey={navigationKey} />
          {!folded && info && <p>{t("app.version", { version: info.version })}</p>}
          {!folded && failed && (
            <p role="alert" className="text-negative">
              {t("app.versionUnavailable")}
            </p>
          )}
          <NewerVersion onUpdating={setUpdating} />
        </div>
      </aside>
      <main className="my-2 mr-2 flex min-h-0 flex-col overflow-hidden rounded-sheet bg-surface p-2">
        {children}
      </main>
    </div>
  );
}
