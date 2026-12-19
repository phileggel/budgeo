import { type KeyboardEvent, type ReactNode, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { type Shortcut, useShortcuts } from "../../ui/shortcuts";
import { Done } from "./Done";
import { FilesStep } from "./FilesStep";
import { Progress } from "./Progress";
import { failureMessage, type Step, stepsOf } from "./presenter";
import { ReviewStep } from "./ReviewStep";
import { SeveralStep } from "./SeveralStep";
import { useMigration } from "./useMigration";
import { WordingsStep } from "./WordingsStep";

const TITLES: Record<Step, string> = {
  files: "migration.stepFiles",
  several: "migration.stepSeveral",
  wordings: "migration.stepWordings",
  review: "migration.stepReview",
};

/**
 * The dialog `migration` (IMV): what it needs, the moves it cannot settle, what it will bring,
 * then what it brought. Nothing is written before its last step.
 */
export function MigrationDialog({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const migration = useMigration();
  const { folderState, step, migrating, result, failure, erase } = migration;
  const preview = folderState.kind === "found" ? folderState.preview : null;
  const erasing = step === "review" && Boolean(preview?.holdings);
  const review = step === "review";
  const ready = preview !== null && (!erasing || erase);
  const confirm = () => void (review ? migration.migrate() : migration.next());
  const main = t(
    !review ? "migration.continue" : erasing ? "migration.eraseAndRun" : "migration.run",
  );

  useDialogShortcuts(main, Boolean(migrating), Boolean(result));
  const body = useRef<HTMLDivElement>(null);
  // UXC-190: the focus goes to the first name refused.
  const refusals = migration.refusals;
  useEffect(() => {
    if (refusals.length === 0) return;
    body.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [refusals]);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (migrating) {
      // IMV-130, IMV-140: nothing leaves or acts while it migrates.
      if (event.key !== "F1") event.preventDefault();
    } else if (event.key === "Escape" || (result && event.key === "Enter")) {
      event.preventDefault();
      onDone();
    } else if (event.key === "Enter" && (event.ctrlKey || isTextField(event.target))) {
      event.preventDefault();
      if (ready) confirm();
    }
  }

  const mainButton = (
    <KeyTip label={main} keys={[t("common.keyCtrl"), t("common.keyEnter")]}>
      {/* UXC-010, IMV-290: the last step has no field, unless it erases. */}
      <Button
        id="migration-main"
        key={step}
        variant={erasing ? "danger" : "primary"}
        disabled={!ready || Boolean(migrating)}
        autoFocus={review && !erasing}
        onClick={confirm}
      >
        {main}
      </Button>
    </KeyTip>
  );
  const actions = result ? (
    <KeyTip label={t("common.done")} keys={[t("common.keyEscape")]}>
      <Button id="migration-done" variant="primary" onClick={onDone} autoFocus>
        {t("common.done")}
      </Button>
    </KeyTip>
  ) : migrating ? (
    mainButton
  ) : (
    <>
      {step !== "files" && (
        <Button id="migration-back" className="mr-auto" onClick={migration.back}>
          {t("migration.back")}
        </Button>
      )}
      <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
        <Button id="migration-cancel" onClick={onDone}>
          {t("common.cancel")}
        </Button>
      </KeyTip>
      {mainButton}
    </>
  );

  let content: ReactNode;
  if (result) {
    content = <Done result={result} />;
  } else if (migrating) {
    content = (
      <>
        <Progress progress={migrating.progress} message="migration.migrating" />
        <p className="text-muted">{t("migration.nothingYet")}</p>
      </>
    );
  } else if (step === "files" || !preview) {
    content = (
      <FilesStep
        folder={migration.folder}
        state={folderState}
        onBrowse={() => void migration.browse()}
      />
    );
  } else if (step === "several") {
    content = (
      <SeveralStep
        choices={preview.choices}
        answers={migration.answers}
        onAnswer={migration.match}
      />
    );
  } else if (step === "wordings") {
    content = (
      <WordingsStep
        preview={preview}
        answers={migration.answers}
        refusals={migration.refusals}
        onAnswer={migration.answer}
      />
    );
  } else {
    content = <ReviewStep preview={preview} erase={erase} onErase={migration.setErase} />;
  }

  const steps = stepsOf(preview);
  return (
    <Dialog
      id="migration"
      title={t("migration.title")}
      size="wide"
      onKeyDown={onKeyDown}
      actions={actions}
    >
      <div ref={body} className="flex flex-col gap-3">
        {!result && (
          <p id="migration-step" className="text-small text-muted">
            {t("migration.step", { step: steps.indexOf(step) + 1, count: steps.length })} ·{" "}
            <span className="font-semibold text-text">{t(TITLES[step])}</span>
          </p>
        )}
        {content}
        {failure && !migrating && (
          <p id="migration-failure" role="alert" className="text-negative">
            {t(failureMessage(failure))}
          </p>
        )}
      </div>
    </Dialog>
  );
}

/** UXC-050: in a one-line field, Enter acts as Ctrl+Enter does; a box or a list keeps its own. */
function isTextField(target: EventTarget) {
  return target instanceof HTMLInputElement && target.type !== "checkbox";
}

/** KSV-030: the keys that act in the dialog's state. */
function useDialogShortcuts(main: string, migrating: boolean, done: boolean) {
  const { t } = useTranslation();
  const enter = t("common.keyEnter");
  const leave = t("common.keyEscape");
  let keys: Shortcut[] = [
    { keys: [t("common.keyCtrl"), enter], label: main },
    { keys: [leave], label: t("common.cancel") },
  ];
  if (migrating) keys = [];
  else if (done) keys = [{ keys: [enter, leave], label: t("common.done") }];
  useShortcuts({ title: t("migration.title"), keys });
}
