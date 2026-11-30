import type { CategoryNode, PayeeSummary } from "../../bindings";
import { categoryChoices, deleteFailure, holds, payeeRefusals, shownPayees } from "./presenter";

// Invented names only.
function payee(id: string, name: string): PayeeSummary {
  return { payee_id: id, name, default_category_id: null, note: null, transaction_count: 0 };
}

function node(
  id: string,
  name: string,
  kind: "income" | "expense",
  group: string | null,
  position: number,
): CategoryNode {
  return {
    category_id: id,
    name,
    kind,
    category_group_id: group,
    position,
    level: group ? 2 : 1,
    category_count: 0,
  };
}

describe("payees presenter", () => {
  it("PYV-180: the name holds the text anywhere, capitals and accents aside", () => {
    expect(holds("Électricité du Sud", "electricite")).toBe(true);
    expect(holds("Électricité du Sud", "DU S")).toBe(true);
    expect(holds("Garage du Pont", "écé")).toBe(false);
    expect(holds("Garage du Pont", "")).toBe(true);
  });

  it("PYV-180, UXC-140: the payees shown are in the alphabetical order of the language", () => {
    const payees = [payee("a", "Marché du Sud"), payee("b", "Électricité du Sud"), payee("c", "X")];
    expect(shownPayees(payees, "sud", "fr").map((p) => p.payee_id)).toEqual(["b", "a"]);
  });

  it("PYV-270: every category, in the order of the tree, each with its path", () => {
    const nodes = [
      node("housing", "Logement", "expense", null, 2),
      node("food", "Alimentation", "expense", null, 1),
      node("bread", "Pain", "expense", "food", 1),
      node("salary", "Salaires", "income", null, 1),
    ];
    expect(categoryChoices(nodes, { income: "Revenus", expense: "Dépenses" })).toEqual([
      { id: "salary", path: "Revenus › Salaires" },
      { id: "food", path: "Dépenses › Alimentation" },
      { id: "bread", path: "Dépenses › Alimentation › Pain" },
      { id: "housing", path: "Dépenses › Logement" },
    ]);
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
