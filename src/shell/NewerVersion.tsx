import { useEffect } from "react";
import { NewerVersionFoot } from "./NewerVersionFoot";
import { useNewerVersion } from "./useNewerVersion";

/**
 * The foot of the view `shell` for a newer version, from its hook; `onUpdating` hears whether
 * an update state is entered (SHV-270).
 */
export function NewerVersion({ onUpdating }: { onUpdating?: (updating: boolean) => void }) {
  const { state, install } = useNewerVersion();
  const updating = state.status !== "idle";
  useEffect(() => {
    onUpdating?.(updating);
  }, [onUpdating, updating]);
  return <NewerVersionFoot state={state} onInstall={install} />;
}
