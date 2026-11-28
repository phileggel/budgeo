import { useTranslation } from "react-i18next";
import { useAppInfo } from "./features/shell/useAppInfo";

export function App() {
  const { t } = useTranslation();
  const { info, failed } = useAppInfo();

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-1 bg-bg text-text">
      <h1 className="text-xl font-semibold">{t("app.title")}</h1>
      {info && (
        <p className="font-mono text-xs text-muted">
          {t("app.version", { version: info.version })}
        </p>
      )}
      {failed && (
        <p role="alert" className="text-xs text-negative">
          {t("app.versionUnavailable")}
        </p>
      )}
    </main>
  );
}
