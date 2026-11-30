import type { PayeeId, PayeesError, PayeeValues } from "../../bindings";
import { commands } from "../../commands";

/**
 * The view `payees`'s only way to the backend. A failed call rejects with the backend's
 * `PayeesError`, or with `{ code: "storage_failure" }` when what came back is not one.
 */
async function call<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error) {
      throw error as PayeesError;
    }
    throw { code: "storage_failure" } satisfies PayeesError;
  }
}

export const payeesGateway = {
  getPayees: () => call(() => commands.getPayees()),
  /**
   * The category tree, for the default category's paths and choice (PYV-270); read under the
   * categories' key, it is the same reading the view `categories` makes. It only fails to be
   * read, which the view shows as UXC-270.
   */
  getCategories: () =>
    commands.getCategories().catch(() => {
      throw { code: "storage_failure" } satisfies PayeesError;
    }),
  createPayee: (payee: PayeeValues) => call(() => commands.createPayee(payee)),
  changePayee: (id: PayeeId, payee: PayeeValues) => call(() => commands.changePayee(id, payee)),
  mergePayee: (id: PayeeId, keptId: PayeeId) => call(() => commands.mergePayee(id, keptId)),
  deletePayee: (id: PayeeId) => call(() => commands.deletePayee(id)),
};
