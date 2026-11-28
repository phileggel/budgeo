// The core's commands, written by hand in the shape tauri-specta generates (ADR-001):
// replaced by the generated calls once tauri-specta lists commands on Tauri 3 (#15).
import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "./bindings";

export const commands = {
  async appInfo(): Promise<AppInfo> {
    return await invoke("app_info");
  },
};
