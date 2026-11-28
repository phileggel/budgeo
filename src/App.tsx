import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AppInfo } from "./bindings";
import { commands } from "./commands";

export function App() {
  const { t } = useTranslation();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    commands
      .appInfo()
      .then((value) => active && setInfo(value))
      .catch(() => active && setFailed(true));
    return () => {
      active = false;
    };
  }, []);

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-2">
      <h1 className="text-2xl font-semibold">{t("app.title")}</h1>
      {info && <p>{t("app.version", { version: info.version })}</p>}
      {failed && <p role="alert">{t("app.versionUnavailable")}</p>}
    </main>
  );
}
