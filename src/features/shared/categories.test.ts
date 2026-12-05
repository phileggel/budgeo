import type { CategoryNode } from "../../bindings";
import { categoryChoices } from "./categories";

/** A category as the core gives it; invented data only. */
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
describe("category paths", () => {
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
});
