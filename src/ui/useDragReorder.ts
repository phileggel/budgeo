import {
  type PointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

/** An item being dragged by its handle, and where a drop would put it (UXC-450 to UXC-470). */
export type Drag = {
  id: string;
  group: string;
  x: number;
  y: number;
  /** The item shown just above the drop; null puts it first in its group (UXC-460). */
  above: string | null;
  /** The pointer is within the item's group: a drop there reorders, elsewhere it cancels. */
  inside: boolean;
};

type Row = { id: string; top: number; bottom: number; left: number; right: number };

/** How far the pointer moves before a press on a handle becomes a drag. */
const THRESHOLD = 4;

/** Where a drop at (`x`, `y`) falls among the shown rows of the dragged item's group. */
export function dropPlace(
  rows: Row[],
  x: number,
  y: number,
): { above: string | null; inside: boolean } {
  if (rows.length === 0) return { above: null, inside: false };
  const half = (rows[0].bottom - rows[0].top) / 2;
  const inside =
    x >= rows[0].left &&
    x <= rows[0].right &&
    y >= rows[0].top - half &&
    y <= rows[rows.length - 1].bottom + half;
  let above: string | null = null;
  for (const row of rows) if ((row.top + row.bottom) / 2 < y) above = row.id;
  return { above, inside };
}

/**
 * Drags an item of a list by its handle, with the pointer (UXC-450 to UXC-470). The rows carry
 * `data-drag-id` and `data-drag-group` inside `container`. A press becomes a drag once the
 * pointer moves; while it lasts, Escape cancels it and no other key acts (UXC-530). A pointer
 * lost to the window (released outside it, the gesture cancelled) cancels it too.
 */
export function useDragReorder(
  container: RefObject<HTMLElement | null>,
  onDrop: (id: string, above: string | null, x: number, y: number) => void,
  /** A drop outside the item's group, where the list lets it land (a tree, CTV-210). */
  onDropElsewhere?: (id: string, x: number, y: number) => void,
) {
  const [press, setPress] = useState<(Drag & { moved: boolean }) | null>(null);
  // The latest drop handler, so that callers need not keep it stable.
  const dropped = useRef(onDrop);
  const elsewhere = useRef(onDropElsewhere);
  useLayoutEffect(() => {
    dropped.current = onDrop;
    elsewhere.current = onDropElsewhere;
  });
  const id = press?.id;
  const group = press?.group;
  const startX = useRef(0);
  const startY = useRef(0);

  const start = useCallback((id: string, group: string, event: PointerEvent<HTMLElement>) => {
    startX.current = event.clientX;
    startY.current = event.clientY;
    setPress({
      id,
      group,
      x: event.clientX,
      y: event.clientY,
      above: null,
      inside: true,
      moved: false,
    });
  }, []);

  useEffect(() => {
    if (id === undefined || group === undefined) return;
    let moved = false;
    function rows(): Row[] {
      const all = container.current?.querySelectorAll<HTMLElement>("[data-drag-group]") ?? [];
      return Array.from(all)
        .filter((row) => row.dataset.dragGroup === group && row.dataset.dragId !== id)
        .map((row) => {
          const rect = row.getBoundingClientRect();
          return {
            id: row.dataset.dragId ?? "",
            top: rect.top,
            bottom: rect.bottom,
            left: rect.left,
            right: rect.right,
          };
        });
    }
    function cancel() {
      setPress(null);
    }
    function move(event: globalThis.PointerEvent) {
      if (
        !moved &&
        Math.abs(event.clientX - startX.current) < THRESHOLD &&
        Math.abs(event.clientY - startY.current) < THRESHOLD
      )
        return;
      moved = true;
      const place = dropPlace(rows(), event.clientX, event.clientY);
      setPress((was) => was && { ...was, x: event.clientX, y: event.clientY, moved, ...place });
    }
    function up(event: globalThis.PointerEvent) {
      setPress(null);
      if (!moved) return;
      const place = dropPlace(rows(), event.clientX, event.clientY);
      if (place.inside) dropped.current(id as string, place.above, event.clientX, event.clientY);
      else elsewhere.current?.(id as string, event.clientX, event.clientY);
    }
    function key(event: KeyboardEvent) {
      if (!moved && event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") cancel();
    }
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      window.removeEventListener("keydown", key, true);
    };
  }, [id, group, container]);

  const drag: Drag | null = press?.moved
    ? {
        id: press.id,
        group: press.group,
        x: press.x,
        y: press.y,
        above: press.above,
        inside: press.inside,
      }
    : null;
  return { drag, start };
}

/**
 * The position an item takes when dropped just after `above` (or first in its group), among
 * positions that run from 1 with no gap; null when it stays where it is (UXC-460).
 */
export function droppedPosition(
  current: number,
  above: { position: number } | null,
): number | null {
  const next = above === null ? 1 : above.position < current ? above.position + 1 : above.position;
  return next === current ? null : next;
}
