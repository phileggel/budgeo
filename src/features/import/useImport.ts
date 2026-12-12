import { useMutation } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type {
  AccountId,
  ImportError,
  ImportProgress,
  ImportResult,
  Language,
  ReplaceOffer,
} from "../../bindings";
import { importGateway } from "./gateway";
import { failureMessage } from "./presenter";

/** The dialog `import`'s states (IMV's mock): `failed` is `idle` with its message. */
export type ImportState =
  | { kind: "idle"; error?: string }
  | { kind: "importing"; progress: ImportProgress | null }
  | { kind: "offer"; offer: ReplaceOffer; forEveryOther: boolean }
  | { kind: "done"; result: ImportResult };

/** The owner's answer about an account (IMV-220, IMV-230), and whether for every other (IMV-280). */
export type OfferAnswer = { replace: boolean; forEveryOther: boolean };

/**
 * The dialog `import`'s state, and its actions: choose the folder, run the import, answer the
 * offer about an account.
 */
export function useImport() {
  const { t, i18n } = useTranslation();
  const [folder, setFolder] = useState("");
  const [state, setState] = useState<ImportState>({ kind: "idle" });
  // A progress or a result that arrives once the dialog is gone changes nothing.
  const shown = useRef(true);
  // The offer shown waits for the owner's answer (IMV-210).
  const answering = useRef<((answer: OfferAnswer) => void) | null>(null);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
      // A dialog gone ends the wait for an answer; the import does not run (below).
      answering.current?.({ replace: false, forEveryOther: false });
      answering.current = null;
    };
  }, []);
  // A write: its failure becomes a state the view maps to its message (frontend rules).
  const importing = useMutation({
    mutationFn: ({ language, replaced }: { language: Language; replaced: AccountId[] }) =>
      importGateway.importFormerSoftware(language, replaced, (progress) => {
        if (shown.current) setState({ kind: "importing", progress });
      }),
  }).mutateAsync;
  const answer = useCallback((given: OfferAnswer) => {
    const resolve = answering.current;
    answering.current = null;
    resolve?.(given);
  }, []);
  /** IMV-280: ticks or unticks the box of the offer shown. */
  const tick = useCallback((forEveryOther: boolean) => {
    setState((was) => (was.kind === "offer" ? { ...was, forEveryOther } : was));
  }, []);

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

  /** IMV-030, IMV-050, IMV-090, IMV-120, IMV-150: the import, then its result or its failure. */
  const run = useCallback(async () => {
    if (!folder) {
      setState({ kind: "idle", error: t("import.noFolder") });
      return;
    }
    setState({ kind: "importing", progress: null });
    const language = i18n.language.startsWith("fr") ? "fr" : "en";
    try {
      const offers = await importGateway.getReplaceOffers(language, (progress) => {
        if (shown.current) setState({ kind: "importing", progress });
      });
      // IMP-225 to IMP-227: one account at a time, until an answer serves every other one.
      const replaced: AccountId[] = [];
      let forEveryOther: boolean | null = null;
      for (const offer of offers) {
        let replace = forEveryOther;
        if (replace === null) {
          if (!shown.current) return;
          const given = await new Promise<OfferAnswer>((resolve) => {
            answering.current = resolve;
            // IMV-240: the box is not ticked each time an offer opens.
            setState({ kind: "offer", offer, forEveryOther: false });
          });
          if (!shown.current) return;
          replace = given.replace;
          if (given.forEveryOther) forEveryOther = given.replace;
        }
        if (replace) replaced.push(offer.account_id);
      }
      if (shown.current) setState({ kind: "importing", progress: null });
      const result = await importing({ language, replaced });
      if (shown.current) setState({ kind: "done", result });
    } catch (error) {
      // IMV-050: a refused folder, or an import that could not finish, is `failed`.
      if (shown.current) setState({ kind: "idle", error: t(failureMessage(error as ImportError)) });
    }
  }, [folder, i18n, t, importing]);

  return { folder, state, browse, run, answer, tick };
}
