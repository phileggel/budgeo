import type {
  Language,
  MigrationAnswers,
  MigrationError,
  MigrationPreview,
  MigrationProgress,
  MigrationResult,
} from "../../bindings";
import { commands } from "../../commands";

/** What a call gives, in the shape tauri-specta generates (#15): its data, or its error. */
export type Result<T> = { status: "ok"; data: T } | { status: "error"; error: MigrationError };

/**
 * A failed migration call gives the backend's `MigrationError`, or `storage_failure` when what
 * came back is not one (the boundary's string). It never rejects (FE-8).
 */
async function call<T>(run: () => Promise<T>): Promise<Result<T>> {
  try {
    return { status: "ok", data: await run() };
  } catch (error) {
    const typed =
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      typeof error.code === "string";
    return {
      status: "error",
      error: typed ? (error as MigrationError) : { code: "storage_failure" },
    };
  }
}

/** The dialog `migration`'s only way to the backend. */
export const migrationGateway = {
  /** The system's folder chooser; the folder chosen, or null (IMV-020). */
  chooseMigrationFolder(): Promise<Result<string | null>> {
    return call(() => commands.chooseMigrationFolder());
  },
  /** What the migration of the chosen folder would bring, reporting its reading (IMP-018). */
  previewMigration(
    language: Language,
    onProgress: (progress: MigrationProgress) => void,
  ): Promise<Result<MigrationPreview>> {
    return call(() => commands.previewMigration(language, onProgress));
  },
  /** What the migration of the folder read would bring with the owner's answers (IMP-018). */
  previewMigrationAnswers(
    language: Language,
    answers: MigrationAnswers,
  ): Promise<Result<MigrationPreview>> {
    return call(() => commands.previewMigrationAnswers(language, answers));
  },
  /**
   * Migrates the chosen folder as its preview read it, with the owner's answers, into an emptied Budgeo when `erase`
   * confirms it (IMP-014), reporting how far it has gone (IMV-080).
   */
  migrateFormerSoftware(
    language: Language,
    answers: MigrationAnswers,
    erase: boolean,
    onProgress: (progress: MigrationProgress) => void,
  ): Promise<Result<MigrationResult>> {
    return call(() => commands.migrateFormerSoftware(language, answers, erase, onProgress));
  },
};
