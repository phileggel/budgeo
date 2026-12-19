import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { MigrationAnswers, PreviewChoice, PreviewMove } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { dateFormatter } from "../../ui/dates";
import { Select } from "../../ui/Select";
import { AnswerMark } from "./AnswerMark";
import { matched, matchOf, takenElsewhere } from "./answers";
import { amountText } from "./presenter";

/** The state `several`: the moves that several transactions could match (IMP-390, IMP-395). */
export function SeveralStep({
  choices,
  answers,
  onAnswer,
}: {
  choices: PreviewChoice[];
  answers: MigrationAnswers;
  onAnswer: (answers: MigrationAnswers) => void;
}) {
  const { t } = useTranslation();
  const isAnswered = ({ transaction }: PreviewChoice) =>
    matchOf(answers, transaction.position) !== undefined;
  return (
    <>
      <p>{t("migration.several")}</p>
      <p id="migration-answered" className="text-small text-muted">
        {t("migration.answeredMoves", {
          count: choices.filter(isAnswered).length,
          total: choices.length,
        })}
      </p>
      <ul className="max-h-[380px] overflow-y-auto rounded-ui border border-line-strong">
        {choices.map((choice, index) => (
          <ChoiceLine
            key={choice.transaction.position}
            choice={choice}
            answers={answers}
            onAnswer={onAnswer}
            isFirst={index === 0}
          />
        ))}
      </ul>
    </>
  );
}

/** The value of "none of them", beside the candidates' positions. */
const NONE = "none";

function ChoiceLine({
  choice,
  answers,
  onAnswer,
  isFirst,
}: {
  choice: PreviewChoice;
  answers: MigrationAnswers;
  onAnswer: (answers: MigrationAnswers) => void;
  isFirst: boolean;
}) {
  const { t, i18n } = useTranslation();
  const formatDate = useMemo(() => dateFormatter(i18n.language), [i18n.language]);
  const { transaction, suggestion } = choice;
  const { position } = transaction;
  const candidates = choice.candidates.filter(
    (one) => !takenElsewhere(answers, position, one.position),
  );
  const chosen = matchOf(answers, position);
  const suggested = candidates.find((one) => one.position === suggestion);
  const wording = transaction.payee_name ?? transaction.note ?? t("migration.noWording");
  const date = formatDate(transaction.transaction_date);
  const about = `${wording}, ${date}`;
  const told = (one: PreviewMove) =>
    [
      one.account_name,
      formatDate(one.transaction_date),
      amountText(one.amount, i18n.language),
      one.payee_name ?? one.note,
    ]
      .filter(Boolean)
      .join(" · ");
  const open = suggested
    ? t("migration.suggestion", {
        account: `${suggested.account_name} · ${formatDate(suggested.transaction_date)}`,
      })
    : t("migration.chooseAmong", { count: candidates.length });
  return (
    <li className="flex items-center gap-3 border-b border-line px-3 py-2 last:border-0">
      <div className="min-w-0 flex-1">
        <p className="font-medium">
          {date} · <Amount amount={transaction.amount} kind="flow" />
        </p>
        <p
          className="truncate text-small text-muted"
          title={`${transaction.account_name} · ${wording}`}
        >
          {transaction.account_name} · {wording}
        </p>
      </div>
      <Select
        id={`migration-choice-${position}`}
        className="w-72 shrink-0"
        aria-label={t("migration.otherSideOf", { about })}
        autoFocus={isFirst}
        value={chosen === undefined ? "" : (chosen ?? NONE)}
        onChange={({ target: { value } }) =>
          onAnswer(
            matched(
              answers,
              position,
              value === "" ? undefined : value === NONE ? null : Number(value),
            ),
          )
        }
      >
        <option value="">{chosen === undefined ? open : t("migration.choose")}</option>
        {candidates.map((one) => (
          <option key={one.position} value={one.position}>
            {told(one)}
          </option>
        ))}
        <option value={NONE}>{t("migration.noneOfThem")}</option>
      </Select>
      <AnswerMark
        id={`migration-accept-${position}`}
        about={about}
        isAnswered={chosen !== undefined}
        onAccept={
          suggested ? () => onAnswer(matched(answers, position, suggested.position)) : undefined
        }
      />
    </li>
  );
}
