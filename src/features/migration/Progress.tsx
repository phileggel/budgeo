import { useTranslation } from "react-i18next";
import type { MigrationProgress } from "../../bindings";

/** IMV-080: how far the reading or the migration has gone; `message` is its text's key. */
export function Progress({
  progress,
  message,
}: {
  progress: MigrationProgress | null;
  message: string;
}) {
  const { t } = useTranslation();
  const done = progress?.done ?? 0;
  const count = progress?.count ?? 0;
  return (
    <div>
      <p id="migration-progress" role="status" className="mb-2">
        {t(message, { count: done, total: count })}
      </p>
      <progress
        id="migration-progress-bar"
        aria-label={t("migration.progressLabel")}
        className="h-1.5 w-full appearance-none overflow-hidden rounded-full bg-surface-2 [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-surface-2 [&::-moz-progress-bar]:rounded-full [&::-webkit-progress-value]:rounded-full [&::-webkit-progress-value]:bg-accent"
        value={done}
        max={Math.max(count, 1)}
      />
    </div>
  );
}
