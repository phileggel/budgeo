import { type KeyboardEvent, useEffect } from "react";
import { Trans, useTranslation } from "react-i18next";
import type { ImportProgress, ReplaceOffer } from "../../bindings";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { Result } from "./Result";
import { type ImportState, useImport } from "./useImport";

/**
 * The dialog `import` (IMV): the folder of the exports, the import and its progress, then what
 * it brought and refused. The folder is filled by "Browse…" only (IMV's mock note).
 */
export function ImportDialog({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const { folder, state, browse, run, answer, tick } = useImport();
  const ctrl = t("common.keyCtrl");
  // IMV-290: each offer opens with no button focused, whatever answered the last one (a
  // button keeps its node from one offer to the next): the dialog itself takes the focus.
  const offered = state.kind === "offer" ? state.offer.account_id : null;
  useEffect(() => {
    if (offered !== null) document.getElementById("import")?.focus();
  }, [offered]);

  // KSV-030: the keys that act in the dialog's state.
  useShortcuts({
    title: t("import.title"),
    keys:
      state.kind === "idle"
        ? [
            { keys: [ctrl, t("common.keyEnter")], label: t("import.run") },
            { keys: [t("common.keyEscape")], label: t("common.cancel") },
          ]
        : state.kind === "offer"
          ? [
              { keys: [ctrl, t("common.keyEnter")], label: t("import.replace") },
              { keys: [t("common.keyEscape")], label: t("import.leave") },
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
    if (state.kind === "importing") {
      // IMV-130, IMV-140: nothing leaves or acts while it imports.
      if (event.key !== "F1") event.preventDefault();
      return;
    }
    if (state.kind === "offer") {
      // IMV-220, IMV-230, IMV-270: Escape answers for the account, not for the dialog; Enter
      // alone acts only on a button that has the focus (IMV-290).
      if (event.key === "Escape") {
        event.preventDefault();
        answer({ replace: false, forEveryOther: state.forEveryOther });
      } else if (event.key === "Enter" && event.ctrlKey) {
        event.preventDefault();
        answer({ replace: true, forEveryOther: state.forEveryOther });
      }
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
    <ImportDialogView
      folder={folder}
      state={state}
      onKeyDown={onKeyDown}
      onBrowse={() => void browse()}
      onRun={() => void run()}
      onDone={onDone}
      onAnswer={(replace) =>
        state.kind === "offer" && answer({ replace, forEveryOther: state.forEveryOther })
      }
      onTick={tick}
    />
  );
}

/** What the dialog `import` shows in each of its states (IMV's mock). */
function ImportDialogView({
  folder,
  state,
  onKeyDown,
  onBrowse,
  onRun,
  onDone,
  onAnswer,
  onTick,
}: {
  folder: string;
  state: ImportState;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  onBrowse: () => void;
  onRun: () => void;
  onDone: () => void;
  onAnswer: (replace: boolean) => void;
  onTick: (forEveryOther: boolean) => void;
}) {
  const { t } = useTranslation();
  const actions =
    state.kind === "offer" ? (
      // IMV-290: no button has the focus as the offer opens.
      <>
        <KeyTip label={t("import.leave")} keys={[t("common.keyEscape")]}>
          <Button id="import-leave" onClick={() => onAnswer(false)}>
            {t("import.leave")}
          </Button>
        </KeyTip>
        <KeyTip label={t("import.replace")} keys={[t("common.keyCtrl"), t("common.keyEnter")]}>
          <Button id="import-replace" variant="primary" onClick={() => onAnswer(true)}>
            {t("import.replace")}
          </Button>
        </KeyTip>
      </>
    ) : state.kind === "done" ? (
      <KeyTip label={t("common.done")} keys={[t("common.keyEscape")]}>
        <Button id="import-done" variant="primary" onClick={onDone} autoFocus>
          {t("common.done")}
        </Button>
      </KeyTip>
    ) : (
      <>
        {state.kind === "idle" && (
          <KeyTip label={t("common.cancel")} keys={[t("common.keyEscape")]}>
            <Button id="import-cancel" onClick={onDone}>
              {t("common.cancel")}
            </Button>
          </KeyTip>
        )}
        <KeyTip label={t("import.run")} keys={[t("common.keyCtrl"), t("common.keyEnter")]}>
          <Button
            id="import-run"
            variant="primary"
            disabled={state.kind === "importing"}
            onClick={onRun}
          >
            {t("import.run")}
          </Button>
        </KeyTip>
      </>
    );

  return (
    <Dialog
      id="import"
      title={t("import.title")}
      size="large"
      onKeyDown={onKeyDown}
      actions={actions}
    >
      {state.kind === "done" ? (
        <Result result={state.result} />
      ) : state.kind === "offer" ? (
        <Offer offer={state.offer} forEveryOther={state.forEveryOther} onTick={onTick} />
      ) : (
        <div className="flex flex-col gap-3">
          <div className="flex items-start gap-2">
            <TextField
              id="import-folder"
              label={t("import.folder")}
              className="flex-1"
              value={folder}
              readOnly
              error={state.kind === "idle" ? state.error : undefined}
            />
            <Button
              id="import-browse"
              className="mt-5"
              disabled={state.kind === "importing"}
              onClick={onBrowse}
            >
              {t("import.browse")}
            </Button>
          </div>
          {state.kind === "importing" ? (
            <Progress progress={state.progress} />
          ) : (
            <p className="text-muted">{t("import.reads")}</p>
          )}
        </div>
      )}
    </Dialog>
  );
}

/** IMV-250, IMV-240: the offer about an account, and the box that answers for every other. */
function Offer({
  offer,
  forEveryOther,
  onTick,
}: {
  offer: ReplaceOffer;
  forEveryOther: boolean;
  onTick: (forEveryOther: boolean) => void;
}) {
  const { t } = useTranslation();
  const current = offer.transaction_count;
  const incoming = offer.export_transaction_count;
  return (
    <div id="import-offer" className="flex flex-col gap-3">
      <p>
        <Trans
          i18nKey="import.offerCounts"
          values={{
            account: offer.account_name,
            current: t("import.offerHas", { count: current }),
            incoming: t("import.offerHolds", { count: incoming }),
          }}
          components={{ account: <strong /> }}
        />
      </p>
      <p className="text-muted">
        {t("import.offerWarning", {
          current: t("import.offerRemoves", { count: current }),
          incoming: t("import.offerImports", { count: incoming }),
        })}
      </p>
      <Checkbox
        id="import-for-every-other"
        label={t("import.forEveryOther")}
        checked={forEveryOther}
        onChange={(event) => onTick(event.target.checked)}
      />
    </div>
  );
}

/** IMV-080: how far the import has gone. */
function Progress({ progress }: { progress: ImportProgress | null }) {
  const { t } = useTranslation();
  const done = progress?.done ?? 0;
  const count = progress?.count ?? 0;
  return (
    <>
      <p role="status">{t("import.progress", { count: done, total: count })}</p>
      <progress
        aria-label={t("import.progressLabel")}
        className="h-1.5 w-full appearance-none overflow-hidden rounded-full bg-surface-2 [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-surface-2 [&::-moz-progress-bar]:rounded-full [&::-webkit-progress-value]:rounded-full [&::-webkit-progress-value]:bg-accent"
        value={done}
        max={Math.max(count, 1)}
      />
    </>
  );
}
