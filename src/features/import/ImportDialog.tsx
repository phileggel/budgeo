import { type KeyboardEvent, useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { ImportProgress, ImportResult } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { TextField } from "../../ui/TextField";
import { dateFormatter } from "../shared/dates";
import { notLinkedInOrder, refusalMessage, refusalPlace, summaryLines } from "./presenter";
import { type ImportState, useImport } from "./useImport";

/**
 * The dialog `import` (IMV): the folder of the exports, the import and its progress, then what
 * it brought and refused. The folder is filled by "Browse…" only (IMV's mock note).
 */
export function ImportDialog({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const { folder, state, browse, run } = useImport();
  const ctrl = t("common.keyCtrl");

  // KSV-030: the keys that act in the dialog's state.
  useShortcuts({
    title: t("import.title"),
    keys:
      state.kind === "idle"
        ? [
            { keys: [ctrl, t("common.keyEnter")], label: t("import.run") },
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
    if (state.kind === "importing") {
      // IMV-130, IMV-140: nothing leaves or acts while it imports.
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
    <ImportDialogView
      folder={folder}
      state={state}
      onKeyDown={onKeyDown}
      onBrowse={() => void browse()}
      onRun={() => void run()}
      onDone={onDone}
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
}: {
  folder: string;
  state: ImportState;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  onBrowse: () => void;
  onRun: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const actions =
    state.kind === "done" ? (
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
        className="h-1.5 w-full appearance-none overflow-hidden rounded-ui bg-surface-2 [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-surface-2 [&::-webkit-progress-value]:bg-accent"
        value={done}
        max={Math.max(count, 1)}
      />
    </>
  );
}

/**
 * IMV-100, IMV-180, IMV-190, IMV-170, IMV-200, IMV-110: what the import brought, the transfers
 * it linked and those with no other side, the accounts whose transactions were already there,
 * the transfers not linked, and each refusal with its reason.
 */
function Result({ result }: { result: ImportResult }) {
  const { t, i18n } = useTranslation();
  const formatDate = useMemo(() => dateFormatter(i18n.language), [i18n.language]);
  const notLinked = useMemo(
    () => notLinkedInOrder(result.not_linked, i18n.language),
    [result.not_linked, i18n.language],
  );
  return (
    <div className="flex flex-col gap-3">
      <div>
        {summaryLines(result).map(([line, parts]) => (
          <p key={line}>
            {t(
              line,
              Object.fromEntries(
                Object.entries(parts).map(([part, [key, count]]) => [part, t(key, { count })]),
              ),
            )}
          </p>
        ))}
        {result.transfers_linked > 0 && (
          <p>{t("import.transfersLinked", { count: result.transfers_linked })}</p>
        )}
        {result.transactions_with_no_other_side > 0 && (
          <p>{t("import.noOtherSide", { count: result.transactions_with_no_other_side })}</p>
        )}
        {result.accounts_with_transactions_already_there > 0 && (
          <p>
            {t("import.transactionsAlreadyThere", {
              count: result.accounts_with_transactions_already_there,
            })}
          </p>
        )}
      </div>
      {notLinked.length > 0 && (
        <div>
          <p className="mb-1 font-semibold">
            {t("import.notLinkedCount", { count: notLinked.length })}
          </p>
          <ul className="rounded-ui border border-line-strong bg-bg">
            {notLinked.map((transaction, index) => (
              <li
                // Two transfers can share an account, a date and an amount.
                // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
                key={index}
                id={`import-not-linked-${index}`}
                className="flex justify-between gap-4 border-b border-line px-2.5 py-1.5 last:border-b-0"
              >
                <span className="whitespace-nowrap">
                  {transaction.account_name} ·{" "}
                  <span className="font-mono">{formatDate(transaction.transaction_date)}</span> ·{" "}
                  <Amount amount={transaction.amount} kind="flow" />
                </span>
                <span className="text-right text-muted">
                  {t("import.candidates", { count: transaction.candidates })}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {result.refused.length > 0 && (
        <div>
          <p className="mb-1 font-semibold text-negative">
            {t("import.refusedCount", { count: result.refused.length })}
          </p>
          <ul className="rounded-ui border border-line-strong bg-bg">
            {result.refused.map((refusal, index) => (
              <li
                // The same name can be refused twice (an export, then its account).
                // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
                key={index}
                id={`import-refusal-${index}`}
                className="flex justify-between gap-4 border-b border-line px-2.5 py-1.5 last:border-b-0"
              >
                {/* IMV-160: an item with an empty name is shown by its line. */}
                <span className="font-mono">
                  {refusal.at ? t(...refusalPlace(refusal.at)) : refusal.what}
                </span>
                <span className="text-muted">{t(...refusalMessage(refusal.reason))}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
