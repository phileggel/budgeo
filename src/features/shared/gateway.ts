import { listen } from "@tauri-apps/api/event";
import type { Changes } from "../../bindings";
import { CHANGES } from "../../commands";

/** The window's way to the core's changes, for every view at once (ADR-002). */
export const sharedGateway = {
  /** Calls `onChanges` with each window event `changes`; returns the unlisten. */
  onChanges: (onChanges: (changes: Changes) => void): Promise<() => void> =>
    listen<Changes>(CHANGES, ({ payload }) => onChanges(payload)),
};
