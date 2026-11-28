import { useEffect, useState } from "react";
import type { AppInfo } from "../../bindings";
import { shellGateway } from "./gateway";

/** The application's name and version, or whether they could not be read. */
export function useAppInfo(): { info: AppInfo | null; failed: boolean } {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    // A result that arrives after the window is gone is ignored.
    let active = true;
    shellGateway
      .appInfo()
      .then((value) => active && setInfo(value))
      .catch(() => active && setFailed(true));
    return () => {
      active = false;
    };
  }, []);

  return { info, failed };
}
