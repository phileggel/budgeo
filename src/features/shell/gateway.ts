import type { AppInfo, DownloadProgress, NewerVersion, NewerVersionError } from "../../bindings";
import { commands } from "../../commands";

/**
 * A failed newer-version call rejects with the backend's `NewerVersionError`, or with the
 * call's own `fallback` code when what came back is not one (the boundary's string).
 */
async function call<T>(run: () => Promise<T>, fallback: NewerVersionError): Promise<T> {
  try {
    return await run();
  } catch (error) {
    if (
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      typeof error.code === "string"
    ) {
      throw error as NewerVersionError;
    }
    throw fallback;
  }
}

/** The view `shell`'s only way to the backend. */
export const shellGateway = {
  appInfo(): Promise<AppInfo> {
    return commands.appInfo();
  },
  /** The version newer than the running one, or null (SHV-100). */
  checkForNewerVersion(): Promise<NewerVersion | null> {
    return call(() => commands.checkForNewerVersion(), { code: "unreachable" });
  },
  /** Resolves once the newer version is received whole and proven (SHV-080, SHV-110). */
  receiveNewerVersion(onProgress: (progress: DownloadProgress) => void): Promise<null> {
    return call(() => commands.receiveNewerVersion(onProgress), { code: "not_received" });
  },
  /** Closes Budgeo, installs the received version and starts it again (SHV-140). */
  installNewerVersion(): Promise<null> {
    return call(() => commands.installNewerVersion(), { code: "not_installed" });
  },
};
