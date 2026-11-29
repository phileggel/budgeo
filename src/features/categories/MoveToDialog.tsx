import { type KeyboardEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import type { CategoryNode, Place } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { useShortcuts } from "../../ui/shortcuts";
import { childrenOf, selfAndBelow } from "./presenter";

type Option = { key: string; label: string; depth: number; place: Place };

/** An option's indent by its depth below the kind. */
const PADDING = ["pl-2.5", "pl-7.5", "pl-12.5", "pl-17.5", "pl-22.5"];

/**
 * The dialog `move-to` (CTV-120 to CTV-140, CTV-260, CTV-330): the category's kind and every
 * category of that kind, except the category and those it holds.
 */
export function MoveToDialog({
  node,
  nodes,
  onMove,
  onCancel,
}: {
  node: CategoryNode;
  nodes: CategoryNode[];
  onMove: (place: Place) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const excluded = selfAndBelow(nodes, node.category_id);
  const options: Option[] = [
    {
      key: node.kind,
      label: t(`categories.kind.${node.kind}`),
      depth: 0,
      place: { at: "top", kind: node.kind },
    },
  ];
  const walk = (group: string | null, depth: number) => {
    for (const child of childrenOf(nodes, node.kind, group)) {
      if (excluded.has(child.category_id)) continue;
      options.push({
        key: child.category_id,
        label: child.name,
        depth,
        place: { at: "under", category_id: child.category_id },
      });
      walk(child.category_id, depth + 1);
    }
  };
  walk(null, 1);
  // CTV-260: the category group it is under, or its kind at the top.
  const start = options.findIndex((o) => o.key === (node.category_group_id ?? node.kind));
  const [chosen, setChosen] = useState(Math.max(0, start));
  const keys = {
    enter: t("conventions.keyEnter"),
    escape: t("conventions.keyEscape"),
  };

  useShortcuts({
    title: t("categories.moveToTitle", { name: node.name }),
    keys: [
      { keys: [keys.enter], label: t("categories.move") },
      { keys: [keys.escape], label: t("conventions.cancel") },
    ],
    shared: [{ keys: ["↑", "↓"], label: t("conventions.shortcutChoices") }],
  });

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setChosen((at) => Math.max(0, Math.min(options.length - 1, at + step)));
    } else if (event.key === "Enter") {
      event.preventDefault();
      onMove(options[chosen].place);
    } else if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    }
  }

  return (
    <Dialog
      id="categories-move-to"
      title={t("categories.moveToTitle", { name: node.name })}
      onKeyDown={onKeyDown}
      actions={
        <>
          <KeyTip label={t("conventions.cancel")} keys={[keys.escape]}>
            <Button id="categories-move-to-cancel" onClick={onCancel}>
              {t("conventions.cancel")}
            </Button>
          </KeyTip>
          <KeyTip label={t("categories.move")} keys={[keys.enter]}>
            <Button
              id="categories-move-to-confirm"
              variant="primary"
              onClick={() => onMove(options[chosen].place)}
            >
              {t("categories.move")}
            </Button>
          </KeyTip>
        </>
      }
    >
      <div
        role="listbox"
        aria-label={t("categories.moveToTitle", { name: node.name })}
        className="max-h-72 overflow-auto rounded-ui border border-line"
      >
        {options.map((option, index) => (
          <div
            key={option.key}
            id={`categories-move-to-${option.key}`}
            role="option"
            aria-selected={index === chosen}
            tabIndex={-1}
            onClick={() => setChosen(index)}
            onDoubleClick={() => onMove(option.place)}
            // The keys are the view's or the dialog's own, on the window or the panel.
            onKeyDown={() => {}}
            className={`flex h-[30px] items-center border-b border-line pr-2.5 last:border-b-0 ${PADDING[option.depth] ?? "pl-17.5"} ${option.depth === 0 ? "text-small font-semibold tracking-wider text-muted uppercase" : ""} ${index === chosen ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : ""}`}
          >
            {option.label}
          </div>
        ))}
      </div>
      <p className="text-xs text-muted">{t("categories.moveToNote", { name: node.name })}</p>
    </Dialog>
  );
}
