import { GripVertical, Plus } from "lucide-react";
import { Fragment, useCallback } from "react";

import { useTranslation } from "react-i18next";
import type { CategoryNode, Place } from "../../bindings";
import { Button } from "../../ui/Button";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { CategoryRow } from "./CategoryRow";
import { ExtraRow } from "./ExtraRow";
import { MoveToDialog } from "./MoveToDialog";
import {
  childrenOf,
  everythingOpen,
  placeBeside,
  placeKey,
  placeUnder,
  type Row,
} from "./presenter";
import { TypedName } from "./TypedName";
import { useCategoriesTree } from "./useCategoriesTree";

/** The category tree, its keys, gestures and dialogs (CTV). */
export function CategoriesTree({ nodes }: { nodes: CategoryNode[] }) {
  const { t } = useTranslation();
  const {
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
  } = useCategoriesTree(nodes);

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

  const closeMenu = useCallback(() => setMenu(null), [setMenu]);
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
    <TypedName
      typing={typing}
      setTyping={setTyping}
      once={once}
      keep={keep}
      drop={drop}
      keyNames={key}
    />
  );

  /** The depth of the categories at `place`: one below its kind or its category group. */
  const depthIn = (place: Place | null) =>
    !place || place.at === "top"
      ? 1
      : (rows.find((r) => r.id === place.category_id)?.depth ?? 0) + 1;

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
    <ExtraRow
      index={index}
      newRowAt={newRowAt}
      addRowAt={addRowAt}
      typed={typed}
      addName={addName}
      addPlace={addPlace}
      newDepth={depthIn(typing ? typing.place : null)}
      addDepth={depthIn(addPlace)}
      current={current}
      startNew={startNew}
      keyNames={key}
    />
  );

  return (
    <>
      <div className="flex items-center gap-2 px-4 pt-3 pb-2">
        <KeyTip label={t("categories.newCategory")} keys={[key.ctrl, "N"]}>
          <Button
            id="categories-new"
            variant="primary"
            onClick={() => current && startNew(current, false)}
          >
            <Plus aria-hidden size={16} />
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
          return (
            <Fragment key={row.id}>
              {extraRow(index)}
              {lineBefore(row) && (
                <div aria-hidden id="categories-drop-line" className="relative h-0">
                  <div className="absolute -top-px right-2 left-2 h-0.5 bg-accent" />
                </div>
              )}
              <CategoryRow
                row={row}
                current={current}
                typing={typing}
                typed={typed}
                open={open}
                drag={drag}
                target={target}
                menu={menu}
                setSelected={setSelected}
                setMessage={setMessage}
                setMenu={setMenu}
                startRenaming={startRenaming}
                start={start}
                fold={fold}
                unfold={unfold}
              />
            </Fragment>
          );
        })}
        {extraRow(rows.length)}
        {nodes.length === 0 && !typing && (
          <div className="grid place-items-center py-8 text-center">
            <p className="mb-1.5 text-subheading font-semibold">{t("categories.emptyTitle")}</p>
            <p className="text-muted">{t("categories.emptyText")}</p>
          </div>
        )}
      </div>
      {message && (
        <p role="alert" className="mx-3 my-2 text-negative">
          {message}
        </p>
      )}
      {drag && (
        <div
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="pointer-events-none fixed z-30 flex h-row items-center gap-2 rounded-ui border-2 border-accent bg-raised px-3 shadow-lg"
        >
          <GripVertical aria-hidden size={14} className="text-muted" />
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
