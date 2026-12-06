import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";

import { useTranslation } from "react-i18next";
import type { CategoryNode, Place } from "../../bindings";
import { Button } from "../../ui/Button";
import { swallowNextClick } from "../../ui/clicks";
import { useDialogOpen } from "../../ui/Dialog";
import { DragHandle } from "../../ui/DragHandle";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { MoreMark } from "../../ui/MoreMark";
import { KEEPS_TYPING, useShortcuts } from "../../ui/shortcuts";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { useSelectedInSight } from "../shared/useSelectedInSight";
import { MoveToDialog } from "./MoveToDialog";
import {
  childrenOf,
  DEEPEST,
  everythingOpen,
  initiallyOpen,
  placeBeside,
  placeKey,
  placeUnder,
  type Row,
  selfAndBelow,
  visibleRows,
} from "./presenter";
import { type CategoryFailure, useCategoryWrites } from "./useCategories";

/** The tree's row at a point of the window, if any. */
function rowAt(x: number, y: number): DOMStringMap | undefined {
  return document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-row-id]")?.dataset;
}

/** A row's indent by its depth: one step per level below the kinds. */
const INDENT = ["w-0", "w-0", "w-5", "w-10", "w-15"];

type Typing = { id: string | null; place: Place; text: string };

/** The category tree, its keys, gestures and dialogs (CTV). */
export function CategoriesTree({ nodes }: { nodes: CategoryNode[] }) {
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
  const key = {
    ctrl: t("conventions.keyCtrl"),
    alt: t("conventions.keyAlt"),
    shift: t("conventions.keyShift"),
    enter: t("conventions.keyEnter"),
    escape: t("conventions.keyEscape"),
    delete: t("conventions.keyDelete"),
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

  // KSV-030: the view's keys, in the order of its spec, then the conventions' it uses.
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

  function menuFor(row: Row): MenuEntry[] {
    if (row.type !== "category") return [];
    const mates = childrenOf(nodes, row.kind, row.node.category_group_id ?? null);
    return [
      {
        id: "rename",
        label: t("categories.rename"),
        keys: ["F2"],
        choose: () => startRenaming(row),
      },
      {
        id: "new",
        label: t("categories.newCategory"),
        keys: [key.ctrl, "N"],
        choose: () => startNew(row, false),
      },
      {
        id: "new-sub",
        label: t("categories.newSubcategory"),
        keys: [key.ctrl, key.shift, "N"],
        // CTV-170: as its key, refused at level 4 with CTV-290.
        choose: () => startNew(row, true),
      },
      "separator",
      {
        id: "up",
        label: t("categories.moveUp"),
        keys: [key.alt, "↑"],
        disabled: row.node.position <= 1,
        choose: () => reorder(row, -1),
      },
      {
        id: "down",
        label: t("categories.moveDown"),
        keys: [key.alt, "↓"],
        disabled: row.node.position >= mates.length,
        choose: () => reorder(row, 1),
      },
      {
        id: "move",
        label: t("categories.moveTo"),
        keys: [key.ctrl, "M"],
        choose: () => setMoveTo(row.node),
      },
      "separator",
      {
        id: "delete",
        label: t("categories.delete"),
        keys: [key.delete],
        danger: true,
        choose: () => remove(row),
      },
    ];
  }

  const closeMenu = useCallback(() => setMenu(null), []);
  const addPlace = current
    ? current.type === "kind"
      ? placeUnder(current)
      : placeBeside(current)
    : null;
  const addKey = addPlace ? placeKey(addPlace) : null;
  const addName = (place: Place | null) =>
    !place
      ? ""
      : place.at === "top"
        ? t(`categories.kind.${place.kind}`)
        : (nodes.find((n) => n.category_id === place.category_id)?.name ?? "");

  /** The index after the last row inside `key`'s group: where its new row and add row go. */
  function endOf(groupKey: string): number {
    const at = rows.findIndex((r) => r.id === groupKey);
    if (at < 0) return rows.length;
    let end = at + 1;
    while (end < rows.length && rows[end].depth > rows[at].depth) end++;
    return end;
  }

  const typed = typing && (
    <span className="flex items-center rounded-ui border border-accent bg-surface outline-2 outline-accent-soft">
      <input
        id="categories-name"
        aria-label={t("categories.fieldName")}
        className="h-6 w-72 bg-transparent px-1.5 outline-none"
        value={typing.text}
        onChange={(e) => setTyping({ ...typing, text: e.target.value })}
        onKeyDown={(e) => {
          // UXC-160: while a name is typed in place, only Enter, Escape and F1 act.
          if (e.key === "Enter") {
            e.preventDefault();
            void once(keep);
          } else if (e.key === "Escape") {
            e.preventDefault();
            drop();
          } else if (e.key === "Tab") {
            e.preventDefault();
          }
        }}
        // biome-ignore lint/a11y/noAutofocus: a name typed in place has the focus (UXC-150)
        autoFocus
      />
      <KeyTip label={t("conventions.dropName")} keys={[key.escape]}>
        <button
          id="categories-name-drop"
          type="button"
          aria-label={t("conventions.dropName")}
          {...KEEPS_TYPING}
          onMouseDown={(e) => e.preventDefault()}
          onClick={drop}
          className="grid h-6 w-6 place-items-center text-muted hover:text-text"
        >
          ✕
        </button>
      </KeyTip>
    </span>
  );

  const newRowAt = typing && typing.id === null ? endOf(placeKey(typing.place)) : -1;
  const addRowAt = !typing && addKey ? endOf(addKey) : -1;

  /** The drop line before a row: just after the category shown above the drop (UXC-460). */
  function lineBefore(row: Row): boolean {
    if (!drag?.inside || row.type !== "category" || row.id === drag.id) return false;
    const group = placeKey(placeBeside(row));
    if (drag.group !== group) return false;
    const mates = childrenOf(nodes, row.kind, row.node.category_group_id ?? null).filter(
      (n) => n.category_id !== drag.id,
    );
    const previous = mates[mates.findIndex((n) => n.category_id === row.id) - 1];
    return (previous?.category_id ?? null) === drag.above;
  }

  const extraRow = (index: number) => (
    <>
      {index === newRowAt && (
        <div className="flex h-row items-center gap-1.5 border-b border-line pr-2 pl-9">
          {typed}
        </div>
      )}
      {index === addRowAt && (
        <div className="flex h-row items-center border-b border-line pr-2 pl-9">
          <KeyTip label={t("categories.addIn", { name: addName(addPlace) })} keys={[key.ctrl, "N"]}>
            <button
              id="categories-add"
              type="button"
              onClick={() => current && startNew(current, current.type === "kind")}
              className="flex items-center gap-2 text-muted hover:text-text"
            >
              <span
                aria-hidden
                className="grid h-5 w-5 place-items-center rounded-ui border border-dashed border-line-strong"
              >
                +
              </span>
              {t("categories.addIn", { name: addName(addPlace) })}
            </button>
          </KeyTip>
        </div>
      )}
    </>
  );

  return (
    <>
      <div className="flex items-center gap-2 border-b border-line px-5 py-2">
        <KeyTip label={t("categories.newCategory")} keys={[key.ctrl, "N"]}>
          <Button
            id="categories-new"
            variant="primary"
            onClick={() => current && startNew(current, false)}
          >
            {t("categories.newCategory")}
          </Button>
        </KeyTip>
        <Button id="categories-expand-all" onClick={() => setOpen(everythingOpen(nodes))}>
          {t("categories.expandAll")}
        </Button>
      </div>
      <div
        ref={tree}
        role="tree"
        aria-label={t("categories.title")}
        className="min-h-0 flex-1 overflow-auto select-none"
      >
        {rows.map((row, index) => {
          const on = row.id === current?.id && !typing;
          const isKind = row.type === "kind";
          const renaming = typing?.id === row.id;
          return (
            <Fragment key={row.id}>
              {extraRow(index)}
              {lineBefore(row) && (
                <div aria-hidden id="categories-drop-line" className="relative h-0">
                  <div className="absolute -top-px right-0 left-2 h-0.5 bg-accent" />
                </div>
              )}
              <div
                id={`categories-row-${row.id}`}
                role="treeitem"
                tabIndex={-1}
                aria-selected={on}
                aria-expanded={row.holds ? open.has(row.id) : undefined}
                aria-level={row.depth + 1}
                data-row-id={row.id}
                data-row-type={row.type}
                {...(isKind
                  ? {}
                  : { "data-drag-id": row.id, "data-drag-group": placeKey(placeBeside(row)) })}
                onClick={() => !typing && (setSelected(row.id), setMessage(null))}
                onDoubleClick={() => !typing && startRenaming(row)}
                onContextMenu={(event) => {
                  event.preventDefault();
                  if (typing || isKind) return;
                  setSelected(row.id);
                  setMenu({ row, at: { x: event.clientX, y: event.clientY } });
                }}
                // The keys are the view's or the dialog's own, on the window or the panel.
                onKeyDown={() => {}}
                className={`group flex h-row items-center gap-1.5 border-b border-line pr-2 pl-3 ${isKind ? "bg-bg text-small font-semibold tracking-wider text-muted uppercase" : ""} ${on ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : ""} ${drag?.id === row.id ? "opacity-40" : ""} ${target === row.id ? "outline-2 -outline-offset-2 outline-accent" : ""}`}
              >
                {isKind ? (
                  <span className="w-4" />
                ) : (
                  <DragHandle
                    label={t("conventions.dragHandle")}
                    selected={on}
                    onStart={(event) => {
                      if (typing) return;
                      setSelected(row.id);
                      start(row.id, placeKey(placeBeside(row)), event);
                    }}
                  />
                )}
                <span className={INDENT[row.depth] ?? "w-15"} />
                <button
                  id={`categories-row-${row.id}-toggle`}
                  type="button"
                  tabIndex={-1}
                  aria-label={t(open.has(row.id) ? "categories.fold" : "categories.unfold")}
                  onClick={(event) => {
                    event.stopPropagation();
                    if (open.has(row.id)) fold(row.id);
                    else unfold(row.id);
                  }}
                  className={`w-4 text-center text-muted ${row.holds ? "" : "invisible"}`}
                >
                  {open.has(row.id) ? "▾" : "▸"}
                </button>
                {renaming ? (
                  typed
                ) : (
                  <span className={`flex-1 ${row.holds && !isKind ? "font-semibold" : ""}`}>
                    {isKind ? t(`categories.kind.${row.kind}`) : row.node.name}
                  </span>
                )}
                {!isKind && !renaming && (
                  <MoreMark
                    id={`categories-row-${row.id}-more`}
                    label={t("conventions.moreActions")}
                    selected={on}
                    open={menu?.row.id === row.id}
                    onOpen={(event) => {
                      if (typing) return;
                      setSelected(row.id);
                      const rect = event.currentTarget.getBoundingClientRect();
                      setMenu({ row, at: { x: rect.right - 240, y: rect.bottom + 4 } });
                    }}
                  />
                )}
              </div>
            </Fragment>
          );
        })}
        {extraRow(rows.length)}
        {nodes.length === 0 && !typing && (
          <div className="grid place-items-center py-8 text-center">
            <p className="mb-1.5 text-base font-semibold">{t("categories.emptyTitle")}</p>
            <p className="text-muted">{t("categories.emptyText")}</p>
          </div>
        )}
      </div>
      {message && (
        <p role="alert" className="mx-5 my-2 text-negative">
          {message}
        </p>
      )}
      {drag && (
        <div
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="pointer-events-none fixed z-30 flex h-row items-center gap-2 rounded-ui border border-accent bg-surface px-3 shadow-xl"
        >
          <span className="text-muted">⠿</span>
          {nodes.find((n) => n.category_id === drag.id)?.name}
        </div>
      )}
      {menu && (
        <Menu
          id="categories-menu"
          label={menu.row.type === "category" ? menu.row.node.name : ""}
          entries={menuFor(menu.row)}
          at={menu.at}
          onClose={closeMenu}
        />
      )}
      {moveTo && (
        <MoveToDialog
          node={moveTo}
          nodes={nodes}
          onCancel={() => setMoveTo(null)}
          onMove={(place) => {
            setMoveTo(null);
            move(moveTo, place);
          }}
        />
      )}
    </>
  );
}
