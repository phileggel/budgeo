import { NewerVersionFoot } from "./NewerVersionFoot";
import { useNewerVersion } from "./useNewerVersion";

/** The foot of the view `shell` for a newer version, from its hook. */
export function NewerVersion() {
  const { state, install } = useNewerVersion();
  return <NewerVersionFoot state={state} onInstall={install} />;
}
