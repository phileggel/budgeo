import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { CategoriesTree } from "./CategoriesTree";
import { useCategories } from "./useCategories";

/** The view `categories` (CTV): its states, from loading to the tree. */
export function CategoriesView() {
  const { t } = useTranslation();
  const { state, reload } = useCategories();
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <header className="border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("categories.title")}</h1>
      </header>
      {state.status === "loading" && (
        <div className="grid flex-1 place-items-center">
          <p className="text-muted">{t("conventions.loading")}</p>
        </div>
      )}
      {state.status === "failed" && (
        <div className="grid flex-1 place-items-center text-center">
          <div>
            <p className="mb-3 font-semibold">{t("conventions.loadFailed")}</p>
            <Button id="categories-retry" variant="primary" onClick={() => void reload()}>
              {t("conventions.tryAgain")}
            </Button>
          </div>
        </div>
      )}
      {state.status === "ready" && <CategoriesTree nodes={state.nodes} />}
    </section>
  );
}
