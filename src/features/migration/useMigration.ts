import { useMutation } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Language, MigrationProgress, MigrationResult } from "../../bindings";
import { migrationGateway } from "./gateway";
import { failureMessages } from "./presenter";

/** The dialog `migration`'s states: a failure is `idle` with its messages. */
export type MigrationState =
  | { kind: "idle"; error?: string }
  | { kind: "migrating"; progress: MigrationProgress | null }
  | { kind: "done"; result: MigrationResult };

/** The dialog `migration`'s state, and its actions: choose the folder, run the migration. */
export function useMigration() {
  const { t, i18n } = useTranslation();
  // IMV-070: empty each time the dialog opens.
  const [folder, setFolder] = useState("");
  const [state, setState] = useState<MigrationState>({ kind: "idle" });
  // A progress or a result that arrives once the dialog is gone changes nothing.
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  // A write: its failure becomes a state the view maps to its message (frontend rules). The
  // preview comes first: the migration accepts only what it read (IMP-022).
  const migrating = useMutation({
    mutationFn: async (language: Language) => {
      const onProgress = (progress: MigrationProgress) => {
        if (shown.current) setState({ kind: "migrating", progress });
      };
      const preview = await migrationGateway.previewMigration(language, onProgress);
      if (preview.status === "error") return preview;
      return migrationGateway.migrateFormerSoftware(language, false, onProgress);
    },
  }).mutateAsync;

  /** IMV-020: the folder chosen fills the field; none chosen leaves the state as it was. */
  const browse = useCallback(async () => {
    const chosen = await migrationGateway.chooseMigrationFolder();
    // A chooser that fails is as no folder chosen.
    if (chosen.status === "ok" && chosen.data) {
      setFolder(chosen.data);
      setState({ kind: "idle" });
    }
  }, []);

  /** IMV-080, IMV-100, IMV-150: the migration, then its result or its failure. */
  const run = useCallback(async () => {
    if (!folder) {
      setState({ kind: "idle", error: t("migration.noFolder") });
      return;
    }
    setState({ kind: "migrating", progress: null });
    const result = await migrating(i18n.language.startsWith("fr") ? "fr" : "en");
    if (!shown.current) return;
    if (result.status === "ok") {
      setState({ kind: "done", result: result.data });
    } else {
      const messages = failureMessages(result.error);
      setState({ kind: "idle", error: messages.map((key) => t(key)).join(" ") });
    }
  }, [folder, i18n, t, migrating]);

  return { folder, state, browse, run };
}
