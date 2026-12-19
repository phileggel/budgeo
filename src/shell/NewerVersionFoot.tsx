import { useTranslation } from "react-i18next";
import { Button } from "../ui/Button";
import type { NewerVersionState } from "./useNewerVersion";

/** What the foot shows in each state: nothing in `idle` (SHV-010). */
export function NewerVersionFoot({
  state,
  onInstall,
}: {
  state: NewerVersionState;
  onInstall: () => void;
}) {
  const { t } = useTranslation();

  if (state.status === "update-available") {
    return (
      <>
        <p className="text-text">{t("shell.newerVersion.available", { version: state.version })}</p>
        <Button
          id="shell-newer-version-install"
          variant="primary"
          className="self-start"
          onClick={onInstall}
        >
          {t("shell.newerVersion.install")}
        </Button>
      </>
    );
  }

  if (state.status === "update-downloading") {
    return (
      <>
        <p className="text-text">
          {t("shell.newerVersion.downloading", { version: state.version, percent: state.percent })}
        </p>
        <div
          id="shell-newer-version-progress"
          role="progressbar"
          aria-label={t("shell.newerVersion.progress")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={state.percent}
          className="h-1.5 w-full overflow-hidden rounded-full bg-surface-2"
        >
          <div className="h-full rounded-full bg-accent" style={{ width: `${state.percent}%` }} />
        </div>
      </>
    );
  }

  if (state.status === "update-failed") {
    return (
      <>
        <p role="alert" className="text-negative">
          {t("shell.newerVersion.failed", { version: state.version })}
        </p>
        <Button id="shell-newer-version-retry" className="self-start" onClick={onInstall}>
          {t("shell.newerVersion.retry")}
        </Button>
      </>
    );
  }

  return null;
}
