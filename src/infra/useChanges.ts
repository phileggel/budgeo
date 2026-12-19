import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { changesGateway } from "./gateway";
import { canBeStale, staleKeys } from "./queries";

/**
 * The one listener of the core's changes (ADR-002): it marks the readings the facts make stale,
 * and only those on screen are read again.
 */
export function useChanges() {
  const client = useQueryClient();
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    changesGateway
      .onChanges((changes) => {
        const keys = staleKeys(changes);
        if (keys === null)
          void client.invalidateQueries({ predicate: (query) => canBeStale(query.queryKey) });
        else for (const queryKey of keys) void client.invalidateQueries({ queryKey });
      })
      .then((stop) => {
        if (!active) return stop();
        unlisten = stop;
        // What changed before the listener was in place is read again once.
        void client.invalidateQueries({ predicate: (query) => canBeStale(query.queryKey) });
      })
      .catch(() => {});
    return () => {
      active = false;
      unlisten?.();
    };
  }, [client]);
}
