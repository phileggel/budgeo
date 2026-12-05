import type { PayeeSummary } from "../../bindings";
import { deleteFailure, payeeRefusals, shownPayees } from "./presenter";

// Invented names only.
function payee(id: string, name: string): PayeeSummary {
  return { payee_id: id, name, default_category_id: null, note: null, transaction_count: 0 };
}

describe("payees presenter", () => {
  it("PYV-180, UXC-140: the payees shown are in the alphabetical order of the language", () => {
    const payees = [payee("a", "Marché du Sud"), payee("b", "Électricité du Sud"), payee("c", "X")];
    expect(shownPayees(payees, "sud", "fr").map((p) => p.payee_id)).toEqual(["b", "a"]);
  });

  it("PYV-200, PYV-260, UXC-290: each refused value has its message at its field", () => {
    expect(payeeRefusals({ code: "refused", refusals: ["name_taken", "note_too_long"] })).toEqual({
      name: "payees.nameTaken",
      note: "payees.noteTooLong",
    });
    expect(payeeRefusals({ code: "refused", refusals: ["name_empty"] })).toEqual({
      name: "conventions.nameEmpty",
    });
    expect(payeeRefusals({ code: "storage_failure" })).toBeNull();
  });

  it("PYV-210, UXC-280: a deletion refused says why", () => {
    expect(deleteFailure({ code: "has_transactions", transaction_count: 3 }, "Garage")).toEqual({
      key: "payees.hasTransactions",
      values: { name: "Garage", count: 3 },
    });
    expect(deleteFailure({ code: "not_found" }, "Garage")).toEqual({
      key: "conventions.changeFailed",
    });
  });
});
