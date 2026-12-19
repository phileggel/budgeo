import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Band } from "../../ui/Band";

/** The view `accounts` with one message in its middle: loading, empty or failed. */
export function Centered({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <Band title={t("accounts.title")} />
      <div className="grid flex-1 place-items-center text-center">
        <div>{children}</div>
      </div>
    </section>
  );
}
