import { useTranslation } from "react-i18next";
import { useAppInfo } from "./features/shell/useAppInfo";

export function App() {
  const { t } = useTranslation();
  const { info, failed } = useAppInfo();

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-2">
      <h1 className="text-2xl font-semibold">{t("app.title")}</h1>
      {info && <p>{t("app.version", { version: info.version })}</p>}
      {failed && <p role="alert">{t("app.versionUnavailable")}</p>}
    </main>
  );
}
