import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { DragHandle } from "../../ui/DragHandle";
import { MoreMark } from "../../ui/MoreMark";
import type { useDragReorder } from "../../ui/useDragReorder";
import { countKey, type Item, type Typing } from "./ListsItems";
import type { ListKind } from "./presenter";

/** An item of the shown tab, with its count and its "…" mark (UXC-370, UXC-450). */
export function ListsItemRow({
  item,
  index,
  on,
  kind,
  groups,
  typing,
  typed,
  menuOpen,
  dragged,
  select,
  startRenaming,
  setMenu,
  start,
}: {
  item: Item;
  index: number;
  on: boolean;
  kind: ListKind;
  groups: boolean;
  typing: Typing | null;
  typed: ReactNode;
  menuOpen: boolean;
  dragged: boolean;
  select: (index: number) => void;
  startRenaming: (item: Item) => void;
  setMenu: (menu: { item: Item; at: { x: number; y: number } }) => void;
  start: ReturnType<typeof useDragReorder>["start"];
}) {
  const { t } = useTranslation();
  return (
    <li
      id={`accounts-lists-item-${item.id}`}
      aria-current={on ? "true" : undefined}
      data-drag-id={item.id}
      data-drag-group="lists"
      onClick={() => !typing && select(index)}
      onDoubleClick={() => !typing && startRenaming(item)}
      onContextMenu={(event) => {
        event.preventDefault();
        if (typing) return;
        select(index);
        setMenu({ item, at: { x: event.clientX, y: event.clientY } });
      }}
      onKeyDown={() => {}}
      className={`group flex h-row items-center gap-2 rounded-ui px-2.5 ${on ? "bg-accent-soft" : "hover:bg-surface-2"} ${dragged ? "opacity-40" : ""}`}
    >
      {groups && (
        <DragHandle
          label={t("common.dragHandle")}
          selected={on}
          onStart={(event) => {
            if (typing) return;
            select(index);
            start(item.id, "lists", event);
          }}
        />
      )}
      {groups && <span className="w-4 text-small text-muted tabular-nums">{index + 1}</span>}
      {typing?.id === item.id ? typed : <span className="flex-1 font-medium">{item.name}</span>}
      <span className="mr-2 text-small text-muted">{t(countKey(kind), { count: item.count })}</span>
      <MoreMark
        id={`accounts-lists-item-${item.id}-more`}
        label={t("common.moreActions")}
        selected={on}
        open={menuOpen}
        onOpen={(event) => {
          if (typing) return;
          select(index);
          const rect = event.currentTarget.getBoundingClientRect();
          setMenu({ item, at: { x: rect.right - 240, y: rect.bottom + 4 } });
        }}
      />
    </li>
  );
}
