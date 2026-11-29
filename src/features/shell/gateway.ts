import type { AppInfo, DownloadProgress, NewerVersion } from "../../bindings";
import { commands } from "../../commands";

/** The view `shell`'s only way to the backend. A failed newer-version call rejects with its
 * NewerVersionError. */
export const shellGateway = {
  appInfo(): Promise<AppInfo> {
    return commands.appInfo();
  },
  /** The version newer than the running one, or null (SHV-100). */
  checkForNewerVersion(): Promise<NewerVersion | null> {
    return commands.checkForNewerVersion();
  },
  /** Resolves once the newer version is received whole and proven (SHV-080, SHV-110). */
  receiveNewerVersion(onProgress: (progress: DownloadProgress) => void): Promise<null> {
    return commands.receiveNewerVersion(onProgress);
  },
  /** Closes Budgeo, installs the received version and starts it again (SHV-140). */
  installNewerVersion(): Promise<null> {
    return commands.installNewerVersion();
  },
};
