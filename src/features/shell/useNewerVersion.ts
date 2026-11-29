import { useCallback, useEffect, useRef, useState } from "react";
import { useDialogOpen } from "../../ui/Dialog";
import { shellGateway } from "./gateway";

/** The states of the view `shell`'s foot for a newer version (SHV, its mock). */
export type NewerVersionState =
  | { status: "idle" }
  | { status: "update-available"; version: string }
  | { status: "update-downloading"; version: string; percent: number; received: boolean }
  | { status: "update-failed"; version: string };

/** A newer version: checked once at start, received on Install or Retry, then installed. */
export function useNewerVersion(): { state: NewerVersionState; install: () => void } {
  const [state, setState] = useState<NewerVersionState>({ status: "idle" });
  const dialogOpen = useDialogOpen();
  const mounted = useRef(true);
  const installing = useRef(false);

  // SHV-100: one check when Budgeo starts; one that cannot be made says nothing (SHV-060).
  useEffect(() => {
    mounted.current = true;
    shellGateway
      .checkForNewerVersion()
      .then((found) => {
        if (mounted.current && found)
          setState({ status: "update-available", version: found.version });
      })
      .catch(() => {});
    return () => {
      mounted.current = false;
    };
  }, []);

  // SHV-030: Install or Retry receives the newer version, its percentage shown (SHV-080).
  const install = useCallback(() => {
    if (state.status !== "update-available" && state.status !== "update-failed") return;
    const version = state.version;
    setState({ status: "update-downloading", version, percent: 0, received: false });
    shellGateway
      .receiveNewerVersion(({ percent }) => {
        if (mounted.current)
          setState((shown) =>
            // A late progress never lowers the 100% of a received version (SHV-180).
            shown.status === "update-downloading" && !shown.received
              ? { ...shown, percent }
              : shown,
          );
      })
      .then(() => {
        if (mounted.current)
          setState((shown) =>
            shown.status === "update-downloading"
              ? { ...shown, percent: 100, received: true }
              : shown,
          );
      })
      .catch(() => {
        if (mounted.current) setState({ status: "update-failed", version });
      });
  }, [state]);

  // SHV-140, SHV-180: once received, installed as soon as no dialog is open.
  useEffect(() => {
    if (state.status !== "update-downloading" || !state.received || dialogOpen) return;
    if (installing.current) return;
    installing.current = true;
    const version = state.version;
    shellGateway.installNewerVersion().catch(() => {
      installing.current = false;
      if (mounted.current) setState({ status: "update-failed", version });
    });
  }, [state, dialogOpen]);

  return { state, install };
}
