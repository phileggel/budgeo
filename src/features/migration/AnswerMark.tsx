import { Check } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { StatusBadge } from "../../ui/StatusBadge";

/** Beside a question: its suggestion to accept, that it is answered, or that it waits. */
export function AnswerMark({
  id,
  about,
  isAnswered,
  onAccept,
}: {
  id: string;
  /** What the question is about, for who does not see its line. */
  about: string;
  isAnswered: boolean;
  /** None when nothing is suggested. */
  onAccept?: () => void;
}) {
  const { t } = useTranslation();
  return (
    <span className="flex w-24 shrink-0 justify-end">
      {isAnswered ? (
        <span className="flex items-center gap-1 text-small text-positive">
          <Check aria-hidden size={14} />
          {t("migration.answered")}
        </span>
      ) : onAccept ? (
        <Button id={id} onClick={onAccept} aria-label={t("migration.acceptFor", { about })}>
          {t("migration.accept")}
        </Button>
      ) : (
        <StatusBadge>{t("migration.toChoose")}</StatusBadge>
      )}
    </span>
  );
}
