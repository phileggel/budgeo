import { useEffect } from "react";

import { useTranslation } from "react-i18next";
import type { CategoryNode } from "../../bindings";
import { useShortcuts } from "../../ui/shortcuts";
import type { Drag } from "../../ui/useDragReorder";
import type { Row } from "./presenter";
import type { Keys, Typing } from "./useCategoriesTree";

type TreeKeys = {
  key: Keys;
  typing: Typing | null;
  menu: { row: Row } | null;
  moveTo: CategoryNode | null;
  dialogOpen: boolean;
  drag: Drag | null;
  rows: Row[];
  current: Row | undefined;
  open: Set<string>;
  setMessage: (message: string | null) => void;
  setSelected: (id: string) => void;
  setMoveTo: (node: CategoryNode) => void;
  startNew: (row: Row, under: boolean) => void;
  startRenaming: (row: Row) => void;
  reorder: (row: Row, step: -1 | 1) => void;
  remove: (row: Row) => void;
  unfold: (id: string) => void;
  fold: (id: string) => void;
};

/** The tree's keys on the window, and the view's shortcuts (CTV, KSV-030). */
export function useTreeKeys({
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
}: TreeKeys) {
  const { t } = useTranslation();

  useEffect(() => {
    if (typing || menu || moveTo || dialogOpen || drag) return;
    function onKey(event: KeyboardEvent) {
      if (event.key === "F1") return;
      const k = event.key.toLowerCase();
      const handled = () => {
        event.preventDefault();
        setMessage(null);
      };
      const index = rows.findIndex((r) => r.id === current?.id);
      if (event.ctrlKey && event.shiftKey && k === "n") {
        handled();
        if (current?.type === "category") startNew(current, true);
      } else if (event.ctrlKey && k === "n") {
        handled();
        if (current) startNew(current, false);
      } else if (event.ctrlKey && k === "m") {
        handled();
        if (current?.type === "category") setMoveTo(current.node);
      } else if (event.altKey && (k === "arrowup" || k === "arrowdown")) {
        handled();
        if (current) reorder(current, k === "arrowup" ? -1 : 1);
      } else if (k === "arrowup" || k === "arrowdown") {
        handled();
        const next =
          k === "arrowup" ? Math.max(0, index - 1) : Math.min(rows.length - 1, index + 1);
        if (rows[next]) setSelected(rows[next].id);
      } else if (k === "arrowright" && current) {
        handled();
        // CTV-020, CTV-030.
        if (current.holds && !open.has(current.id)) unfold(current.id);
        else if (current.holds && rows[index + 1]) setSelected(rows[index + 1].id);
      } else if (k === "arrowleft" && current) {
        handled();
        // CTV-040, CTV-050.
        if (current.holds && open.has(current.id)) fold(current.id);
        else if (current.type === "category")
          setSelected(current.node.category_group_id ?? current.kind);
      } else if (event.key === "F2") {
        handled();
        if (current) startRenaming(current);
      } else if (event.key === "Delete") {
        handled();
        if (current) remove(current);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // KSV-030: the view's keys, in the order of its spec, then the common frontend spec's it uses.
  useShortcuts({
    title: t("categories.title"),
    keys: [
      { keys: ["←", "→"], label: t("categories.shortcutFold") },
      { keys: [key.ctrl, "N"], label: t("categories.newCategory") },
      { keys: [key.ctrl, key.shift, "N"], label: t("categories.newSubcategory") },
      { keys: ["F2"], label: t("categories.rename") },
      { keys: [key.enter], label: t("categories.shortcutKeepName") },
      { keys: [key.alt, "↑", "↓"], label: t("categories.shortcutMove") },
      { keys: [key.ctrl, "M"], label: t("categories.moveTo") },
      { keys: [key.delete], label: t("categories.delete") },
      { keys: [key.escape], label: t("categories.shortcutDropName") },
    ],
    shared: [{ keys: ["↑", "↓"], label: t("categories.shortcutSelect") }],
  });
}
