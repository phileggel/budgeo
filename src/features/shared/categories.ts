import type { CategoryId, CategoryKind, CategoryNode } from "../../bindings";

/** A category with its path, its kind first (PYV-270): to choose it, or to find it (TRV-160). */
export type CategoryChoice = { id: CategoryId; path: string };

const KINDS: CategoryKind[] = ["income", "expense"];

/**
 * Every category, of both kinds and at every level, in the order of the category tree (its
 * kinds, then each category before those it holds, by position), each with its path (PYV-270).
 */
export function categoryChoices(
  nodes: CategoryNode[],
  kinds: Record<CategoryKind, string>,
): CategoryChoice[] {
  const choices: CategoryChoice[] = [];
  const walk = (kind: CategoryKind, group: string | null, path: string) => {
    const children = nodes
      .filter((n) => n.kind === kind && (n.category_group_id ?? null) === group)
      .sort((a, b) => a.position - b.position);
    for (const child of children) {
      const own = `${path} › ${child.name}`;
      choices.push({ id: child.category_id, path: own });
      walk(kind, child.category_id, own);
    }
  };
  for (const kind of KINDS) walk(kind, null, kinds[kind]);
  return choices;
}
