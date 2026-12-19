import i18n from "../../infra/i18n/config";
import { categoryFailure } from "./presenter";

describe("categories presenter", () => {
  it("CTV-350, CAT-090: a category transactions are filed under gives its message, with its name", async () => {
    const failure = categoryFailure({ code: "has_transactions", transaction_count: 4 }, "Food");
    expect(failure).toEqual({ key: "categories.hasTransactions", values: { name: "Food" } });
    const english = i18n.getFixedT("en");
    expect(english(failure.key, failure.values ?? {})).toBe(
      "“Food” cannot be deleted: transactions are filed under it.",
    );
  });
});
