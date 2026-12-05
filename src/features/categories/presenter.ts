import type { CategoriesError, CategoryKind, CategoryNode, Place } from "../../bindings";

/** A row of the tree: a kind (CTV-320) or a category. */
export type Row =
  | { type: "kind"; id: CategoryKind; kind: CategoryKind; depth: 0; holds: boolean }
  | {
      type: "category";
      id: string;
      kind: CategoryKind;
      depth: number;
      node: CategoryNode;
      holds: boolean;
    };

const KINDS: CategoryKind[] = ["income", "expense"];

/** The deepest level a category may sit at (CAT-030). */
export const DEEPEST = 4;

/** The categories directly under `group` (or at the top of `kind`), by position (UXC-140). */
export function childrenOf(
  nodes: CategoryNode[],
  kind: CategoryKind,
  group: string | null,
): CategoryNode[] {
  return nodes
    .filter((n) => n.kind === kind && (n.category_group_id ?? null) === group)
    .sort((a, b) => a.position - b.position);
}

/**
 * The rows shown, in tree order: each kind, then what it holds that is unfolded
 * (CTV-240, CTV-250: kinds unfolded, category groups folded, until the owner changes it).
 */
export function visibleRows(nodes: CategoryNode[], open: Set<string>): Row[] {
  const rows: Row[] = [];
  const walk = (kind: CategoryKind, group: string | null, depth: number) => {
    for (const node of childrenOf(nodes, kind, group)) {
      const holds = node.category_count > 0;
      rows.push({ type: "category", id: node.category_id, kind, depth, node, holds });
      if (holds && open.has(node.category_id)) walk(kind, node.category_id, depth + 1);
    }
  };
  for (const kind of KINDS) {
    const holds = childrenOf(nodes, kind, null).length > 0;
    rows.push({ type: "kind", id: kind, kind, depth: 0, holds });
    if (open.has(kind)) walk(kind, null, 1);
  }
  return rows;
}

/** The kinds and category groups to unfold when the view opens (CTV-240, CTV-250). */
export function initiallyOpen(): Set<string> {
  return new Set<string>(KINDS);
}

/** Every kind and category group unfolded ("Expand all", CTV-060). */
export function everythingOpen(nodes: CategoryNode[]): Set<string> {
  return new Set<string>([
    ...KINDS,
    ...nodes.filter((n) => n.category_count > 0).map((n) => n.category_id),
  ]);
}

/** The place beside a row (CTV-070, Ctrl+N): its category group, or the top of its kind. */
export function placeBeside(row: Row): Place {
  if (row.type === "kind") return { at: "top", kind: row.kind };
  const group = row.node.category_group_id;
  return group ? { at: "under", category_id: group } : { at: "top", kind: row.kind };
}

/** The place under a category (CTV-080, Ctrl+Shift+N), or the top of a kind. */
export function placeUnder(row: Row): Place {
  return row.type === "kind" ? { at: "top", kind: row.kind } : { at: "under", category_id: row.id };
}

/** The key of the place's row: its category group, or its kind. */
export function placeKey(place: Place): string {
  return place.at === "top" ? place.kind : place.category_id;
}

/** The categories `id` holds, at any depth, and itself (CTV-330: not offered by `move-to`). */
export function selfAndBelow(nodes: CategoryNode[], id: string): Set<string> {
  const out = new Set<string>([id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const n of nodes) {
      if (n.category_group_id && out.has(n.category_group_id) && !out.has(n.category_id)) {
        out.add(n.category_id);
        grew = true;
      }
    }
  }
  return out;
}

/** A refused change's message key and values (CTV-280 to CTV-310, CTV-350, UXC-280 otherwise). */
export function categoryFailure(
  error: CategoriesError,
  name: string,
): { key: string; values?: Record<string, string | number> } {
  switch (error.code) {
    case "refused":
      switch (error.refusals[0]) {
        case "name_empty":
          return { key: "conventions.nameEmpty" };
        case "name_too_long":
          return { key: "conventions.nameTooLong" };
        default:
          return { key: "categories.nameTaken" };
      }
    case "too_deep":
      return { key: "categories.tooDeep" };
    case "holds_categories":
      return {
        key: "categories.holdsCategories",
        values: { name, count: error.category_count },
      };
    case "has_transactions":
      // CTV-350: the message names the category, not the count.
      return { key: "categories.hasTransactions", values: { name } };
    case "other_kind":
      return { key: "categories.otherKind" };
    case "inside_itself":
      // CTV-220: the view never asks it; should it come back, nothing changed.
      return { key: "conventions.changeFailed" };
    default:
      return { key: "conventions.changeFailed" };
  }
}
