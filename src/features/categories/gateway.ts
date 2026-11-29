import type { CategoriesError, CategoryId, Place } from "../../bindings";
import { commands } from "../../commands";

/**
 * The view `categories`'s only way to the backend. A failed call rejects with the backend's
 * `CategoriesError`, or with `{ code: "storage_failure" }` when what came back is not one.
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error) {
      throw error as CategoriesError;
    }
    throw { code: "storage_failure" } satisfies CategoriesError;
  }
}

export const categoriesGateway = {
  getCategories: () => call(() => commands.getCategories()),
  createCategory: (name: string, place: Place) => call(() => commands.createCategory(name, place)),
  renameCategory: (id: CategoryId, name: string) => call(() => commands.renameCategory(id, name)),
  reorderCategory: (id: CategoryId, position: number) =>
    call(() => commands.reorderCategory(id, position)),
  moveCategory: (id: CategoryId, place: Place) => call(() => commands.moveCategory(id, place)),
  deleteCategory: (id: CategoryId) => call(() => commands.deleteCategory(id)),
};
