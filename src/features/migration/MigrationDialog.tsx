import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import type { MigrationProgress } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { Result } from "./Result";
import { type MigrationState, useMigration } from "./useMigration";

/**
 * The dialog `migration` (IMV): the folder of the exports, the migration and its progress, then what
 * it brought and refused. The folder is filled by "Browse…" only (IMV's mock note).
 */
export function MigrationDialog({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const { folder, state, browse, run } = useMigration();
  const ctrl = t("common.keyCtrl");
  // KSV-030: the keys that act in the dialog's state.
  useShortcuts({
    title: t("migration.title"),
    keys:
      state.kind === "idle"
        ? [
            { keys: [ctrl, t("common.keyEnter")], label: t("migration.run") },
            { keys: [t("common.keyEscape")], label: t("common.cancel") },
          ]
        : state.kind === "done"
          ? [
              {
                keys: [t("common.keyEnter"), t("common.keyEscape")],
                label: t("common.done"),
              },
            ]
          : [],
  });

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (state.kind === "migrating") {
      // IMV-130, IMV-140: nothing leaves or acts while it migrates.
      if (event.key !== "F1") event.preventDefault();
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      onDone();
    } else if (state.kind === "done" && event.key === "Enter") {
      event.preventDefault();
      onDone();
    } else if (state.kind === "idle" && event.key === "Enter" && event.ctrlKey) {
      event.preventDefault();
      void run();
    }
  }

  return (
    <MigrationDialogView
      folder={folder}
      state={state}
      onKeyDown={onKeyDown}
      onBrowse={() => void browse()}
      onRun={() => void run()}
      onDone={onDone}
    />
  );
}

/** What the dialog `migration` shows in each of its states (IMV's mock). */
function MigrationDialogView({
  folder,
  state,
  onKeyDown,
  onBrowse,
  onRun,
  onDone,
}: {
  folder: string;
  state: MigrationState;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  onBrowse: () => void;
  onRun: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const actions =
    state.kind === "done" ? (
      <KeyTip label={t("common.done")} keys={[t("common.keyEscape")]}>
        <Button id="migration-done" variant="primary" onClick={onDone} autoFocus>
          {t("common.done")}
        </Button>
      </KeyTip>
    ) : (
      <>
        {state.kind === "idle" && (
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="migration-cancel" onClick={onDone}>
              {t("common.cancel")}
            </Button>
          </KeyTip>
        )}
        <KeyTip label={t("migration.run")} keys={[t("common.keyCtrl"), t("common.keyEnter")]}>
          <Button
            id="migration-run"
            variant="primary"
            disabled={state.kind === "migrating"}
            onClick={onRun}
          >
            {t("migration.run")}
          </Button>
        </KeyTip>
      </>
    );

  return (
    <Dialog
      id="migration"
      title={t("migration.title")}
      size="large"
      onKeyDown={onKeyDown}
      actions={actions}
    >
      {state.kind === "done" ? (
        <Result result={state.result} />
      ) : (
        <div className="flex flex-col gap-3">
          <div className="flex items-start gap-2">
            <TextField
              id="migration-folder"
              label={t("migration.folder")}
              className="flex-1"
              value={folder}
              readOnly
              error={state.kind === "idle" ? state.error : undefined}
            />
            <Button
              id="migration-browse"
              className="mt-5"
              disabled={state.kind === "migrating"}
              onClick={onBrowse}
            >
              {t("migration.browse")}
            </Button>
          </div>
          {state.kind === "migrating" ? (
            <Progress progress={state.progress} />
          ) : (
            <p className="text-muted">{t("migration.reads")}</p>
          )}
        </div>
      )}
    </Dialog>
  );
}

/** IMV-080: how far the migration has gone. */
function Progress({ progress }: { progress: MigrationProgress | null }) {
  const { t } = useTranslation();
  const done = progress?.done ?? 0;
  const count = progress?.count ?? 0;
  return (
    <>
      <p id="migration-progress" role="status">
        {t("migration.progress", { count: done, total: count })}
      </p>
      <progress
        id="migration-progress-bar"
        aria-label={t("migration.progressLabel")}
        className="h-1.5 w-full appearance-none overflow-hidden rounded-full bg-surface-2 [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-surface-2 [&::-moz-progress-bar]:rounded-full [&::-webkit-progress-value]:rounded-full [&::-webkit-progress-value]:bg-accent"
        value={done}
        max={Math.max(count, 1)}
      />
    </>
  );
}
