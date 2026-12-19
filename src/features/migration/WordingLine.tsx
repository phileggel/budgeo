import { Trans, useTranslation } from "react-i18next";
import type {
  MigrationAnswers,
  MigrationPreview,
  NewAccountRefusal,
  PreviewWording,
  WordingBecomes,
} from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";
import { AnswerMark } from "./AnswerMark";
import {
  answered,
  answerOf,
  newInvestmentChanged,
  newInvestments,
  withNewInvestment,
} from "./answers";
import { nameMessage } from "./presenter";

const PLAIN = "plain";
const NEW = "new";
const LISTED = "listed:";
const GIVEN = "given:";

/** The drop-down's value that stands for an answer. */
function optionOf(becomes: WordingBecomes | undefined): string {
  switch (becomes?.kind) {
    case undefined:
      return "";
    case "listed_account":
      return LISTED + becomes.account_name;
    case "new_account":
      return GIVEN + becomes.new_account;
    case "plain":
      return PLAIN;
  }
}

/** A wording, what it becomes, and what its answer needs (IMP-360, IMP-370). */
export function WordingLine({
  at,
  wording,
  preview,
  answers,
  refusals,
  onAnswer,
}: {
  at: number;
  wording: PreviewWording;
  preview: MigrationPreview;
  answers: MigrationAnswers;
  refusals: NewAccountRefusal[];
  onAnswer: (answers: MigrationAnswers) => void;
}) {
  const { t } = useTranslation();
  const text = wording.wording;
  const shown = text || t("migration.noWording");
  const becomes = answerOf(answers, text);
  const given = newInvestments(answers, preview.wordings);
  const mine = given.find((account) => account.shownBy === text);
  const answer = (next: WordingBecomes | undefined) => onAnswer(answered(answers, text, next));

  function choose(value: string) {
    if (value === "") answer(undefined);
    else if (value === NEW)
      onAnswer(withNewInvestment(answers, text, preview.proposed_account_group));
    else if (value === PLAIN) {
      answer({ kind: "plain", outgoing_category: null, incoming_category: null });
    } else if (value.startsWith(LISTED)) {
      answer({ kind: "listed_account", account_name: value.slice(LISTED.length) });
    } else answer({ kind: "new_account", new_account: Number(value.slice(GIVEN.length)) });
  }

  return (
    <li className="border-b border-line px-3 py-2 last:border-0">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium" title={shown}>
            {shown}
          </p>
          <p className="flex gap-2 whitespace-nowrap text-small text-muted">
            <span>{t("migration.transfers", { count: wording.transaction_count })}</span>
            {wording.outgoing < 0 && (
              <span>
                <Trans
                  i18nKey="migration.goneOut"
                  components={{ amount: <Amount amount={wording.outgoing} kind="column" /> }}
                />
              </span>
            )}
            {wording.incoming > 0 && (
              <span>
                <Trans
                  i18nKey="migration.comeIn"
                  components={{ amount: <Amount amount={wording.incoming} kind="column" /> }}
                />
              </span>
            )}
          </p>
        </div>
        <Select
          id={`migration-wording-${at}`}
          className="w-56 shrink-0"
          aria-label={t("migration.whatIs", { about: shown })}
          autoFocus={at === 0}
          value={optionOf(becomes)}
          onChange={({ target: { value } }) => choose(value)}
        >
          <option value="">
            {wording.suggestion && !becomes
              ? t("migration.suggestion", { account: wording.suggestion })
              : t("migration.choose")}
          </option>
          {preview.listed_accounts.map((name) => (
            <option key={name} value={LISTED + name}>
              {t("migration.investment", { name })}
            </option>
          ))}
          {given.map((account) => (
            <option key={account.at} value={GIVEN + account.at}>
              {account === mine
                ? t("migration.newInvestment")
                : t("migration.investment", { name: account.name })}
            </option>
          ))}
          {!mine && <option value={NEW}>{t("migration.newInvestment")}</option>}
          <option value={PLAIN}>{t("migration.expensesOrIncome")}</option>
        </Select>
        <AnswerMark
          id={`migration-accept-${at}`}
          about={shown}
          isAnswered={becomes !== undefined}
          onAccept={
            wording.suggestion
              ? () => answer({ kind: "listed_account", account_name: wording.suggestion ?? "" })
              : undefined
          }
        />
      </div>
      {mine && (
        <NewInvestment
          id={`migration-new-${at}`}
          account={answers.new_accounts[mine.at]}
          accountGroups={preview.account_groups}
          refusal={refusals.find((refused) => refused.new_account === mine.at)}
          onChange={(change) => onAnswer(newInvestmentChanged(answers, mine.at, change))}
        />
      )}
      {becomes?.kind === "plain" && (
        <PlainCategories
          id={`migration-categories-${at}`}
          wording={wording}
          becomes={becomes}
          preview={preview}
          onChange={answer}
        />
      )}
    </li>
  );
}

/** IMV-360: a new investment's name and account group. */
function NewInvestment({
  id,
  account,
  accountGroups,
  refusal,
  onChange,
}: {
  id: string;
  account: { name: string; account_group: string };
  accountGroups: string[];
  refusal: NewAccountRefusal | undefined;
  onChange: (change: { name?: string; account_group?: string }) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="mt-2 flex gap-3">
      <TextField
        id={`${id}-name`}
        className="flex-1"
        label={t("migration.investmentName")}
        value={account.name}
        error={refusal && t(nameMessage(refusal.refusal))}
        onChange={({ target }) => onChange({ name: target.value })}
      />
      <div className="flex-1">
        <label htmlFor={`${id}-group`} className="mb-1 block text-small font-medium">
          {t("migration.investmentGroup")}
        </label>
        <Select
          id={`${id}-group`}
          value={account.account_group}
          onChange={({ target }) => onChange({ account_group: target.value })}
        >
          {accountGroups.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
      </div>
    </div>
  );
}

/** IMV-430, IMV-500: a category for each direction the wording's transactions have. */
function PlainCategories({
  id,
  wording,
  becomes,
  preview,
  onChange,
}: {
  id: string;
  wording: PreviewWording;
  becomes: Extract<WordingBecomes, { kind: "plain" }>;
  preview: MigrationPreview;
  onChange: (becomes: WordingBecomes) => void;
}) {
  const { t } = useTranslation();
  const directions = [
    {
      key: "outgoing_category",
      label: "migration.expenseCategory",
      kind: "expense",
      other: preview.other_expenses,
      has: wording.outgoing < 0,
    },
    {
      key: "incoming_category",
      label: "migration.incomeCategory",
      kind: "income",
      other: preview.other_income,
      has: wording.incoming > 0,
    },
  ] as const;
  return (
    <div className="mt-2 flex gap-3">
      {directions
        .filter(({ has }) => has)
        .map(({ key, label, kind, other }) => (
          <div key={key} className="flex-1">
            <label htmlFor={`${id}-${kind}`} className="mb-1 block text-small font-medium">
              {t(label)}
            </label>
            <Select
              id={`${id}-${kind}`}
              value={becomes[key] ?? ""}
              onChange={({ target }) => onChange({ ...becomes, [key]: target.value || null })}
            >
              <option value="">{other}</option>
              {preview.categories
                .filter((category) => category.kind === kind && category.name !== other)
                .map(({ name, path }) => (
                  <option key={name} value={name}>
                    {path.join(" › ")}
                  </option>
                ))}
            </Select>
          </div>
        ))}
    </div>
  );
}
