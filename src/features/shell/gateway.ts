import type { AppInfo } from "../../bindings";
import { commands } from "../../commands";

/** The view `shell`'s only way to the backend. */
export const shellGateway = {
  appInfo(): Promise<AppInfo> {
    return commands.appInfo();
  },
};
