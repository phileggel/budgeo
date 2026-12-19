import { CircleAlert, CircleCheck, CircleDashed } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/TextField";
import { Progress } from "./Progress";
import { folderMessages, type Need, type NeedState, needStates } from "./presenter";
import { Refusals } from "./Refusals";
import type { FolderState } from "./useMigration";

const NEEDS: { need: Need; name: string; from: string }[] = [
  { need: "accounts", name: "migration.needAccounts", from: "migration.needAccountsFrom" },
  { need: "groups", name: "migration.needGroups", from: "migration.needGroupsFrom" },
  { need: "categories", name: "migration.needCategories", from: "migration.needCategoriesFrom" },
  { need: "payees", name: "migration.needPayees", from: "migration.needPayeesFrom" },
];

/** The states `needs`, `reading`, `needs-missing` and `needs-found`: the folder of the exports. */
export function FilesStep({
  folder,
  state,
  onBrowse,
}: {
  folder: string;
  state: FolderState;
  onBrowse: () => void;
}) {
  const { t } = useTranslation();
  const error = state.kind === "missing" ? state.error : null;
  const preview = state.kind === "found" ? state.preview : null;
  const states = preview
    ? needStates([], preview.account_export_count, preview.refused_export_count)
    : error
      ? needStates(error.problems, error.account_export_count, error.refused.length)
      : null;
  const messages = error ? folderMessages(error.problems) : [];
  return (
    <>
      <p>{t("migration.needs")}</p>
      <ul className="rounded-ui bg-surface-2 py-1">
        {NEEDS.map(({ need, name, from }) => (
          <NeedLine key={need} id={need} name={t(name)} from={t(from)} state={states?.[need]} />
        ))}
      </ul>
      <div className="flex items-start gap-2">
        <TextField
          id="migration-folder"
          label={t("migration.folder")}
          className="flex-1"
          value={folder}
          placeholder={t("migration.folderHint")}
          readOnly
          autoFocus
        />
        <Button
          id="migration-browse"
          className="mt-5"
          disabled={state.kind === "reading"}
          onClick={onBrowse}
        >
          {t("migration.browse")}
        </Button>
      </div>
      {state.kind === "reading" && (
        <Progress progress={state.progress} message="migration.reading" />
      )}
      {messages.length > 0 && (
        <div id="migration-folder-messages" role="alert" className="text-negative">
          {messages.map((message) => (
            <p key={message}>{t(message)}</p>
          ))}
        </div>
      )}
      {/* IMV-520: each refused export says why none can be migrated. */}
      {error?.problems.includes("no_usable_account_export") && <Refusals refused={error.refused} />}
      {preview && (
        <Refusals refused={preview.result.refused} heading="migration.willNotBeMigrated" />
      )}
    </>
  );
}

function NeedLine({
  id,
  name,
  from,
  state,
}: {
  id: Need;
  name: string;
  from: string;
  state: NeedState | undefined;
}) {
  const { t } = useTranslation();
  const Icon = !state ? CircleDashed : state.found ? CircleCheck : CircleAlert;
  const tone = !state ? "text-muted" : state.found ? "text-positive" : "text-negative";
  return (
    <li id={`migration-need-${id}`} className="flex items-start gap-2.5 px-3 py-2">
      <Icon aria-hidden size={16} className={`mt-px shrink-0 ${tone}`} />
      <span className="flex-1">
        <span className="font-medium">{name}</span>
        <span className="block text-small text-muted">{from}</span>
      </span>
      {state && (
        <span className={state.found ? "text-muted" : "text-negative"}>
          {t(state.message, state.values)}
        </span>
      )}
    </li>
  );
}
