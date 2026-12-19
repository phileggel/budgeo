import { ChevronDown, ChevronRight } from "lucide-react";
import type { PointerEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { DragHandle } from "../../ui/DragHandle";
import { MoreMark } from "../../ui/MoreMark";
import { PlainButton } from "../../ui/PlainButton";
import type { Drag } from "../../ui/useDragReorder";
import { placeBeside, placeKey, type Row } from "./presenter";
import type { Typing } from "./useCategoriesTree";

/** A row's indent by its depth: one step per level below the kinds (shared with its extra rows). */
export const INDENT = ["w-0", "w-[22px]", "w-[44px]", "w-[66px]", "w-[88px]"];

/** A row of the tree: a kind or a category, with its handle, toggle and actions (CTV). */
export function CategoryRow({
  row,
  current,
  typing,
  typed,
  open,
  drag,
  target,
  menu,
  setSelected,
  setMessage,
  setMenu,
  startRenaming,
  start,
  fold,
  unfold,
}: {
  row: Row;
  current: Row | undefined;
  typing: Typing | null;
  typed: ReactNode;
  open: Set<string>;
  drag: Drag | null;
  target: string | undefined;
  menu: { row: Row } | null;
  setSelected: (id: string) => void;
  setMessage: (message: string | null) => void;
  setMenu: (menu: { row: Row; at: { x: number; y: number } }) => void;
  startRenaming: (row: Row) => void;
  start: (id: string, group: string, event: PointerEvent<HTMLElement>) => void;
  fold: (id: string) => void;
  unfold: (id: string) => void;
}) {
  const { t } = useTranslation();
  const on = row.id === current?.id && !typing;
  const isKind = row.type === "kind";
  const renaming = typing?.id === row.id;
  return (
    <div
      id={`categories-row-${row.id}`}
      role="treeitem"
      tabIndex={-1}
      aria-selected={on}
      aria-expanded={row.holds ? open.has(row.id) : undefined}
      aria-level={row.depth + 1}
      data-row-id={row.id}
      data-row-type={row.type}
      {...(isKind ? {} : { "data-drag-id": row.id, "data-drag-group": placeKey(placeBeside(row)) })}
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
      className={`group flex items-center rounded-ui pr-2 ${isKind ? "h-11 text-base font-semibold" : "h-row"} ${on ? "bg-accent-soft" : "hover:bg-surface-2"} ${drag?.id === row.id ? "opacity-40" : ""} ${target === row.id ? "outline-2 -outline-offset-2 outline-accent" : ""}`}
    >
      {isKind ? (
        <span className="w-4 shrink-0" />
      ) : (
        <DragHandle
          label={t("common.dragHandle")}
          selected={on}
          onStart={(event) => {
            if (typing) return;
            setSelected(row.id);
            start(row.id, placeKey(placeBeside(row)), event);
          }}
        />
      )}
      <span className={`shrink-0 ${INDENT[row.depth] ?? "w-[88px]"}`} />
      <PlainButton
        id={`categories-row-${row.id}-toggle`}
        type="button"
        tabIndex={-1}
        aria-label={t(open.has(row.id) ? "categories.fold" : "categories.unfold")}
        onClick={(event) => {
          event.stopPropagation();
          if (open.has(row.id)) fold(row.id);
          else unfold(row.id);
        }}
        className={`grid w-4 shrink-0 place-items-center text-muted ${row.holds ? "" : "invisible"}`}
      >
        {open.has(row.id) ? (
          <ChevronDown aria-hidden size={14} />
        ) : (
          <ChevronRight aria-hidden size={14} />
        )}
      </PlainButton>
      {renaming ? (
        typed
      ) : (
        <span className={`ml-1.5 flex-1 truncate ${row.holds && !isKind ? "font-semibold" : ""}`}>
          {isKind ? t(`categories.kind.${row.kind}`) : row.node.name}
        </span>
      )}
      {!isKind && !renaming && (
        <MoreMark
          id={`categories-row-${row.id}-more`}
          label={t("common.moreActions")}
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
  );
}
