import { type RefObject, useLayoutEffect } from "react";
import { scrollToShow } from "./lists";

/**
 * Keeps a list's selected item whole in sight (UXC-085). `list` is the element that scrolls,
 * `itemId` the id of the selected item's element (null when none is selected), `place` its
 * place in the list: the list scrolls when the selection changes and when its item moves.
 */
export function useSelectedInSight(
  list: RefObject<HTMLElement | null>,
  itemId: string | null,
  place: number,
): void {
  // biome-ignore lint/correctness/useExhaustiveDependencies: place stands for where the item is
  useLayoutEffect(() => {
    const item = itemId === null ? null : document.getElementById(itemId);
    if (!list.current || !item) return;
    const next = scrollToShow(
      list.current.scrollTop,
      list.current.getBoundingClientRect(),
      item.getBoundingClientRect(),
    );
    if (next !== list.current.scrollTop) list.current.scrollTop = next;
  }, [list, itemId, place]);
}
