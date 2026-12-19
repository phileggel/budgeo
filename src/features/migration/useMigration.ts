import { useMutation } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type {
  Language,
  MigrationAnswers,
  MigrationError,
  MigrationPreview,
  MigrationProgress,
  MigrationResult,
  NewAccountRefusal,
} from "../../bindings";
import { NO_ANSWERS } from "./answers";
import { migrationGateway } from "./gateway";
import { type Step, stepsOf } from "./presenter";

type FolderUnusable = Extract<MigrationError, { code: "folder_unusable" }>;

/** What the first step knows of the folder: `needs`, `reading`, `needs-missing`, `needs-found`. */
export type FolderState =
  | { kind: "needs" }
  | { kind: "reading"; progress: MigrationProgress | null }
  | { kind: "missing"; error: FolderUnusable }
  | { kind: "found"; preview: MigrationPreview };

/** The dialog `migration`'s state, and its actions (IMV). */
export function useMigration() {
  const { i18n } = useTranslation();
  const language: Language = i18n.language.startsWith("fr") ? "fr" : "en";
  // IMV-070, IMV-040: all of it starts again each time the dialog opens.
  const [folder, setFolder] = useState("");
  const [folderState, setFolderState] = useState<FolderState>({ kind: "needs" });
  const [step, setStep] = useState<Step>("files");
  const [answers, setAnswers] = useState<MigrationAnswers>(NO_ANSWERS);
  const [refusals, setRefusals] = useState<NewAccountRefusal[]>([]);
  const [erase, setErase] = useState(false);
  const [failure, setFailure] = useState<MigrationError | null>(null);
  const [migrating, setMigrating] = useState<{ progress: MigrationProgress | null } | null>(null);
  const [result, setResult] = useState<MigrationResult | null>(null);
  // The last preview asked for: an earlier one that ends after it is dropped.
  const asked = useRef(0);
  // One step at a time: a second Ctrl+Enter while it is prepared does nothing.
  const going = useRef(false);

  const reading = useMutation({
    mutationFn: () =>
      migrationGateway.previewMigration(language, (progress) =>
        setFolderState((was) => (was.kind === "reading" ? { kind: "reading", progress } : was)),
      ),
  }).mutateAsync;
  const planning = useMutation({
    mutationFn: (given: MigrationAnswers) =>
      migrationGateway.previewMigrationAnswers(language, given),
  }).mutateAsync;
  const writing = useMutation({
    mutationFn: () =>
      migrationGateway.migrateFormerSoftware(language, answers, erase, (progress) =>
        // A progress that comes after the end is dropped: it would show the migration again.
        setMigrating((was) => was && { progress }),
      ),
  }).mutateAsync;

  /** IMV-020, IMV-030: the folder chosen is read at once, and the answers are dropped. */
  async function browse() {
    const chosen = await migrationGateway.chooseMigrationFolder();
    // A chooser that fails is as no folder chosen.
    if (chosen.status === "error" || !chosen.data) return;
    asked.current += 1;
    const mine = asked.current;
    setFolder(chosen.data);
    setAnswers(NO_ANSWERS);
    setRefusals([]);
    setFailure(null);
    setFolderState({ kind: "reading", progress: null });
    const read = await reading();
    if (mine !== asked.current) return;
    if (read.status === "ok") {
      setFolderState({ kind: "found", preview: read.data });
    } else if (read.error.code === "folder_unusable") {
      setFolderState({ kind: "missing", error: read.error });
    } else {
      setFolderState({ kind: "needs" });
      setFailure(read.error);
    }
  }

  /** The preview with these answers; null when it failed, or another was asked for since. */
  async function plan(given: MigrationAnswers) {
    asked.current += 1;
    const mine = asked.current;
    const planned = await planning(given);
    if (mine !== asked.current) return null;
    if (planned.status === "ok") {
      setFailure(null);
      setFolderState({ kind: "found", preview: planned.data });
      return planned.data;
    }
    if (planned.error.code === "new_account_refused") setRefusals(planned.error.refusals);
    else setFailure(planned.error);
    return null;
  }

  /** IMV-390: an answer about a move can change the steps that follow. */
  function match(given: MigrationAnswers) {
    setAnswers(given);
    void plan(matchesOnly(given));
  }

  /** IMV-370: a name changed drops its refusal. */
  function answer(given: MigrationAnswers) {
    setAnswers(given);
    setRefusals([]);
  }

  /** IMV-240: the box is not ticked each time the last step is shown. */
  function show(next: Step) {
    setErase(false);
    setFailure(null);
    setStep(next);
  }

  /** IMV-300, IMV-310, IMV-320, IMV-510: the next step that has something to show. */
  async function next() {
    if (folderState.kind !== "found" || going.current) return;
    going.current = true;
    try {
      const preview = await plan(step === "wordings" ? answers : matchesOnly(answers));
      if (!preview) return;
      const steps = stepsOf(preview);
      show(steps[steps.indexOf(step) + 1] ?? "review");
    } finally {
      going.current = false;
    }
  }

  /** IMV-330: the answers stay. */
  function back() {
    if (folderState.kind !== "found") return;
    const steps = stepsOf(folderState.preview);
    show(steps[steps.indexOf(step) - 1] ?? "files");
  }

  /** IMV-380, IMV-400, IMV-050. */
  async function migrate() {
    if (folderState.kind !== "found" || going.current) return;
    if (folderState.preview.holdings && !erase) return;
    going.current = true;
    setFailure(null);
    setMigrating({ progress: null });
    try {
      const done = await writing();
      if (done.status === "ok") {
        setResult(done.data);
        return;
      }
      setErase(false);
      // What Budgeo holds is read again: it is not empty when the core says so (IMP-014).
      if (done.error.code === "not_empty") await plan(answers);
      setFailure(done.error);
    } finally {
      setMigrating(null);
      going.current = false;
    }
  }

  return {
    folder,
    folderState,
    step,
    answers,
    refusals,
    erase,
    failure,
    migrating,
    result,
    browse,
    match,
    answer,
    setErase,
    next,
    back,
    migrate,
  };
}

export type Migration = ReturnType<typeof useMigration>;

/** What the steps after `several` are planned on: no new account's name can refuse it. */
function matchesOnly(answers: MigrationAnswers): MigrationAnswers {
  return { ...NO_ANSWERS, matches: answers.matches };
}
