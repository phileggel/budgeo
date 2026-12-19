import { useEffect, useMemo, useRef, useState } from "react";

import { useTranslation } from "react-i18next";
import type { CategoryNode, Place } from "../../bindings";
import { swallowNextClick } from "../../ui/clicks";
import { useDialogOpen } from "../../ui/Dialog";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { useSelectedInSight } from "../../ui/useSelectedInSight";
import {
  childrenOf,
  DEEPEST,
  initiallyOpen,
  placeBeside,
  placeKey,
  placeUnder,
  type Row,
  selfAndBelow,
  visibleRows,
} from "./presenter";
import { type CategoryFailure, useCategoryWrites } from "./useCategories";
import { useTreeKeys } from "./useTreeKeys";

/** The tree's row at a point of the window, if any. */
function rowAt(x: number, y: number): DOMStringMap | undefined {
  return document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-row-id]")?.dataset;
}

export type Typing = { id: string | null; place: Place; text: string };

/** The names of the keys, as the view shows them. */
export type Keys = Record<"ctrl" | "alt" | "shift" | "enter" | "escape" | "delete", string>;

/** The category tree's state, its changes, gestures and keys (CTV). */
export function useCategoriesTree(nodes: CategoryNode[]) {
  const { t } = useTranslation();
  const writes = useCategoryWrites();
  const dialogOpen = useDialogOpen();
  const [open, setOpen] = useState(initiallyOpen);
  const [selected, setSelected] = useState<string>("income");
  const [typing, setTyping] = useState<Typing | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [menu, setMenu] = useState<{ row: Row; at: { x: number; y: number } } | null>(null);
  const [moveTo, setMoveTo] = useState<CategoryNode | null>(null);
  const [follow, setFollow] = useState<string | null>(null);
  const tree = useRef<HTMLDivElement>(null);
  const busy = useRef(false);
  const rows = useMemo(() => visibleRows(nodes, open), [nodes, open]);
  const current = rows.find((r) => r.id === selected) ?? rows[0];
  useSelectedInSight(
    tree,
    current ? `categories-row-${current.id}` : null,
    current ? rows.indexOf(current) : -1,
  );
  const key: Keys = {
    ctrl: t("common.keyCtrl"),
    alt: t("common.keyAlt"),
    shift: t("common.keyShift"),
    enter: t("common.keyEnter"),
    escape: t("common.keyEscape"),
    delete: t("common.keyDelete"),
  };

  // A category kept or moved is selected once the tree shows it (UXC-170, CTV-130).
  useEffect(() => {
    if (follow && rows.some((r) => r.id === follow)) {
      setSelected(follow);
      setFollow(null);
    }
  }, [rows, follow]);

  async function once(run: () => Promise<void>) {
    if (busy.current) return;
    busy.current = true;
    try {
      await run();
    } finally {
      busy.current = false;
    }
  }

  /** Shows a change's refusal; a change made clears the message (UXC-240). */
  function failed(failure: CategoryFailure): boolean {
    setMessage(failure ? t(failure.key, failure.values ?? {}) : null);
    return failure !== null;
  }

  function unfold(id: string) {
    setOpen((was) => new Set(was).add(id));
  }

  function fold(id: string) {
    setOpen((was) => {
      const next = new Set(was);
      next.delete(id);
      return next;
    });
  }

  function startNew(row: Row, under: boolean) {
    setMessage(null);
    const place = under ? placeUnder(row) : placeBeside(row);
    // CTV-080: refused at once when the new category would be below level 4.
    if (under && row.type === "category" && row.node.level >= DEEPEST) {
      setMessage(t("categories.tooDeep"));
      return;
    }
    unfold(placeKey(place));
    setTyping({ id: null, place, text: "" });
  }

  function startRenaming(row: Row) {
    if (row.type !== "category") return;
    setMessage(null);
    setTyping({ id: row.id, place: placeBeside(row), text: row.node.name });
  }

  async function keep() {
    if (!typing) return;
    let id = typing.id;
    let failure: CategoryFailure = null;
    if (id === null) {
      const created = await writes.create(typing.text, typing.place);
      if (created.made) id = created.id;
      else failure = created.failure;
    } else {
      failure = await writes.rename(id, typing.text);
    }
    if (failed(failure) || id === null) return;
    setTyping(null);
    setMessage(null);
    setFollow(id);
  }

  function drop() {
    setTyping(null);
    setMessage(null);
  }

  function reorder(row: Row, step: -1 | 1) {
    if (row.type !== "category") return;
    const mates = childrenOf(nodes, row.kind, row.node.category_group_id ?? null);
    const position = row.node.position + step;
    if (position < 1 || position > mates.length) return;
    void once(async () => {
      if (!failed(await writes.reorder(row.id, position, row.node.name))) setFollow(row.id);
    });
  }

  function move(node: CategoryNode, place: Place) {
    void once(async () => {
      if (failed(await writes.move(node.category_id, place, node.name))) return;
      // CTV-130, CTV-210: its new category group unfolded, the category selected.
      unfold(placeKey(place));
      setFollow(node.category_id);
    });
  }

  function remove(row: Row) {
    if (row.type !== "category") return;
    // The row after it is selected once it goes, or the one before it (UXC-100).
    const index = rows.findIndex((r) => r.id === row.id);
    const next = rows[index + 1]?.depth >= 1 ? rows[index + 1] : rows[index - 1];
    void once(async () => {
      if (failed(await writes.remove(row.id, row.node.name))) return;
      if (next) setSelected(next.id);
    });
  }

  // The row under the drag, outlined as where it would land (CTV-210).
  const [target, setTarget] = useState<string | undefined>();

  // CTV-210: dropped onto a category or a kind (the middle of its row), it moves under it.
  function moveOnto(id: string, x: number, y: number): boolean {
    const node = nodes.find((n) => n.category_id === id);
    const element = document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-row-id]");
    const onto = element?.dataset;
    if (!node || !element || !onto?.rowId) return false;
    // CTV-220: dropped on itself or a category it holds, nothing changes.
    if (selfAndBelow(nodes, id).has(onto.rowId)) return true;
    const rect = element.getBoundingClientRect();
    const middle =
      rect.height === 0 || (y > rect.top + rect.height / 4 && y < rect.bottom - rect.height / 4);
    if (!middle) return false;
    move(
      node,
      onto.rowType === "kind"
        ? { at: "top", kind: onto.rowId as "income" | "expense" }
        : { at: "under", category_id: onto.rowId },
    );
    return true;
  }

  // UXC-460 between the categories beside it; CTV-210 onto another category or a kind.
  const { drag, start } = useDragReorder(
    tree,
    (id, aboveId, x, y) => {
      if (moveOnto(id, x, y)) return;
      const node = nodes.find((n) => n.category_id === id);
      if (!node) return;
      setSelected(id);
      const above = aboveId === null ? null : nodes.find((n) => n.category_id === aboveId);
      const position = droppedPosition(node.position, above ?? null);
      if (position !== null)
        void once(async () => {
          failed(await writes.reorder(id, position, node.name));
        });
    },
    (id, x, y) => {
      moveOnto(id, x, y);
    },
  );

  useEffect(() => {
    setTarget(drag && !drag.inside ? rowAt(drag.x, drag.y)?.rowId : undefined);
  }, [drag?.x, drag?.y, drag?.inside, drag]);

  // UXC-480: a click outside the name typed in place keeps it, and nothing else.
  const typingNow = typing !== null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: keep reads the name typed now
  useEffect(() => {
    if (!typingNow) return;
    function down(event: MouseEvent) {
      const target = event.target as HTMLElement;
      if (target.id === "categories-name" || target.closest("[data-keeps-typing]")) return;
      event.preventDefault();
      event.stopPropagation();
      swallowNextClick();
      void once(keep);
    }
    window.addEventListener("mousedown", down, true);
    return () => window.removeEventListener("mousedown", down, true);
  }, [typingNow, typing?.text]);

  useTreeKeys({
    key,
    typing,
    menu,
    moveTo,
    dialogOpen,
    drag,
    rows,
    current,
    open,
    setMessage,
    setSelected,
    setMoveTo,
    startNew,
    startRenaming,
    reorder,
    remove,
    unfold,
    fold,
  });

  return {
    open,
    setOpen,
    setSelected,
    typing,
    setTyping,
    message,
    setMessage,
    menu,
    setMenu,
    moveTo,
    setMoveTo,
    tree,
    rows,
    current,
    key,
    once,
    unfold,
    fold,
    startNew,
    startRenaming,
    keep,
    drop,
    reorder,
    move,
    remove,
    target,
    drag,
    start,
  };
}
