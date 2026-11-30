import { useMutation } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ImportError, ImportProgress, ImportResult, Language } from "../../bindings";
import { importGateway } from "./gateway";
import { refusedFolderMessage } from "./presenter";

/** The dialog `import`'s states (IMV's mock): `failed` is `idle` with its message. */
export type ImportState =
  | { kind: "idle"; error?: string }
  | { kind: "importing"; progress: ImportProgress | null }
  | { kind: "done"; result: ImportResult; stopped: boolean };

const nothing: ImportResult = {
  created_open: 0,
  created_to_sort: 0,
  already_there: 0,
  account_groups_created: 0,
  refused: [],
};

/** The dialog `import`'s state, and its two actions: choose the folder, run the import. */
export function useImport() {
  const { t, i18n } = useTranslation();
  const [folder, setFolder] = useState("");
  const [state, setState] = useState<ImportState>({ kind: "idle" });
  // A progress or a result that arrives once the dialog is gone changes nothing.
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  // A write: its failure becomes a state the view maps to its message (frontend rules).
  const importing = useMutation({
    mutationFn: (language: Language) =>
      importGateway.importFormerSoftware(language, (progress) => {
        if (shown.current) setState({ kind: "importing", progress });
      }),
  }).mutateAsync;

  // IMV-070: the folder of the last import since Budgeo started.
  useEffect(() => {
    let active = true;
    importGateway
      .getImportFolder()
      .then((chosen) => {
        if (active && chosen) setFolder(chosen);
      })
      // A starting value that cannot be read leaves the field empty: the owner browses.
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  /** IMV-020: the folder chosen fills the field; none chosen leaves the state as it was. */
  const browse = useCallback(async () => {
    try {
      const chosen = await importGateway.chooseImportFolder();
      if (chosen) {
        setFolder(chosen);
        setState({ kind: "idle" });
      }
    } catch {
      // As no folder chosen.
    }
  }, []);

  /** IMV-030, IMV-050, IMV-090, IMV-120: the import, then its result or its refusal. */
  const run = useCallback(async () => {
    if (!folder) {
      setState({ kind: "idle", error: t("import.noFolder") });
      return;
    }
    setState({ kind: "importing", progress: null });
    const language = i18n.language.startsWith("fr") ? "fr" : "en";
    try {
      const result = await importing(language);
      if (shown.current) setState({ kind: "done", result, stopped: false });
    } catch (error) {
      if (!shown.current) return;
      const message = refusedFolderMessage(error as ImportError);
      if (message) setState({ kind: "idle", error: t(message) });
      // IMV-050: stopped before its end; what it created stays.
      else setState({ kind: "done", result: nothing, stopped: true });
    }
  }, [folder, i18n, t, importing]);

  return { folder, state, browse, run };
}
