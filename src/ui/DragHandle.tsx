import type { PointerEvent } from "react";

/**
 * The drag handle of an item of a list the owner can reorder, shown on the selected item and on
 * the one under the pointer (UXC-450).
 */
export function DragHandle({
  label,
  selected,
  onStart,
}: {
  label: string;
  selected: boolean;
  onStart: (event: PointerEvent<HTMLSpanElement>) => void;
}) {
  return (
    <span
      role="presentation"
      title={label}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        event.stopPropagation();
        onStart(event);
      }}
      className={`grid w-4 shrink-0 cursor-grab touch-none place-items-center text-muted select-none ${selected ? "" : "invisible group-hover:visible"}`}
    >
      ⠿
    </span>
  );
}
