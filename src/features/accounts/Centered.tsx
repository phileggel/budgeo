import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

/** The view `accounts` with one message in its middle: loading, empty or failed. */
export function Centered({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <header className="border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("accounts.title")}</h1>
      </header>
      <div className="grid flex-1 place-items-center text-center">
        <div>{children}</div>
      </div>
    </section>
  );
}
