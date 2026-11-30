import type { ImportError, ImportProgress, ImportResult, Language } from "../../bindings";
import { commands } from "../../commands";

/**
 * A failed import call rejects with the backend's `ImportError`, or with `storage_failure`
 * when what came back is not one (the boundary's string).
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    if (
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      typeof error.code === "string"
    ) {
      throw error as ImportError;
    }
    throw { code: "storage_failure" } satisfies ImportError;
  }
}

/** The dialog `import`'s only way to the backend. */
export const importGateway = {
  /** The folder chosen last since Budgeo started, or null (IMV-070). */
  getImportFolder(): Promise<string | null> {
    return call(() => commands.getImportFolder());
  },
  /** The system's folder chooser; the folder chosen, or null (IMV-020). */
  chooseImportFolder(): Promise<string | null> {
    return call(() => commands.chooseImportFolder());
  },
  /** Imports the chosen folder, reporting how far it has gone (IMV-030, IMV-080). */
  importFormerSoftware(
    language: Language,
    onProgress: (progress: ImportProgress) => void,
  ): Promise<ImportResult> {
    return call(() => commands.importFormerSoftware(language, onProgress));
  },
};
