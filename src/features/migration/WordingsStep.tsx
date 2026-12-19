import { useTranslation } from "react-i18next";
import type { MigrationAnswers, MigrationPreview, NewAccountRefusal } from "../../bindings";
import { Button } from "../../ui/Button";
import { answerOf, openSuggestions, suggestionsAccepted } from "./answers";
import { WordingLine } from "./WordingLine";

/**
 * The states `one-sided`, `one-sided-new` and `one-sided-refused`: the moves with no other side,
 * by wording (IMP-340 to IMP-370).
 */
export function WordingsStep({
  preview,
  answers,
  refusals,
  onAnswer,
}: {
  preview: MigrationPreview;
  answers: MigrationAnswers;
  refusals: NewAccountRefusal[];
  onAnswer: (answers: MigrationAnswers) => void;
}) {
  const { t } = useTranslation();
  const { wordings } = preview;
  const suggestions = openSuggestions(answers, wordings);
  return (
    <>
      <p>
        {preview.transfers_linked > 0 &&
          `${t("migration.linkedOutright", { count: preview.transfers_linked })} `}
        {t("migration.oneSided", {
          count: wordings.reduce((sum, wording) => sum + wording.transaction_count, 0),
          expenses: preview.other_expenses,
          income: preview.other_income,
        })}
      </p>
      <div className="flex min-h-row items-center justify-between">
        <p id="migration-answered" className="text-small text-muted">
          {t("migration.answeredWordings", {
            count: wordings.filter(({ wording }) => answerOf(answers, wording)).length,
            total: wordings.length,
          })}
        </p>
        {suggestions.length > 0 && (
          <Button
            id="migration-accept-all"
            onClick={() => onAnswer(suggestionsAccepted(answers, wordings))}
          >
            {t("migration.acceptAll", { count: suggestions.length })}
          </Button>
        )}
      </div>
      <ul className="max-h-[340px] overflow-y-auto rounded-ui border border-line-strong">
        {wordings.map((wording, index) => (
          <WordingLine
            key={wording.wording}
            at={index}
            wording={wording}
            preview={preview}
            answers={answers}
            refusals={refusals}
            onAnswer={onAnswer}
          />
        ))}
      </ul>
    </>
  );
}
