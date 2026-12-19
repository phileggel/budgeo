import { useTranslation } from "react-i18next";
import type { MigrationRefusal } from "../../bindings";
import { refusalMessage, refusalPlace } from "./presenter";

/** IMV-110: what is refused, each with its reason, under `heading`; nothing when nothing is. */
export function Refusals({
  refused,
  heading,
}: {
  refused: MigrationRefusal[];
  /** The key of the heading, which counts them; none when a message above says it. */
  heading?: string;
}) {
  const { t } = useTranslation();
  if (refused.length === 0) return null;
  return (
    <div>
      {heading && (
        <p className="mb-1 font-semibold text-negative">{t(heading, { count: refused.length })}</p>
      )}
      <ul className="max-h-[132px] overflow-y-auto rounded-ui bg-surface-2 py-1">
        {refused.map((refusal, index) => (
          <li
            // The same name can be refused twice (an export, then its account).
            // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
            key={index}
            id={`migration-refusal-${index}`}
            className="flex justify-between gap-4 px-3 py-1.5"
          >
            {/* IMV-160: an item with an empty name is shown by its line. */}
            <span className="font-medium">
              {refusal.at ? t(...refusalPlace(refusal.at)) : refusal.what}
            </span>
            <span className="text-muted">{t(...refusalMessage(refusal.reason))}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
