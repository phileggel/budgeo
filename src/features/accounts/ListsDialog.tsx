import { Plus } from "lucide-react";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { PlainButton } from "../../ui/PlainButton";
import { useShortcuts } from "../../ui/shortcuts";
import { ListsItemRow } from "./ListsItemRow";
import { type Item, TABS } from "./ListsItems";
import { ListsNameField } from "./ListsNameField";
import { useListsEditing } from "./useListsEditing";

/**
 * The lists dialog: account groups, banks, holders and payment methods (ACV-130 to ACV-200,
 * ACV-370, ACV-380, ACV-440 to ACV-490, ACV-530 to ACV-550; UXC-130, UXC-150 to UXC-180,
 * UXC-350 to UXC-500). Its changes apply at once; the core's changes bring the lists up to date
 * (ADR-002).
 */
export function ListsDialog({ lists, onDone }: { lists: AccountLists; onDone: () => void }) {
  const { t } = useTranslation();
  const {
    tab,
    selected,
    typing,
    setTyping,
    message,
    retrying,
    menu,
    setMenu,
    list,
    kind,
    groups,
    reading,
    read,
    items,
    retry,
    once,
    show,
    select,
    keep,
    drop,
    remove,
    reorder,
    startAdding,
    startRenaming,
    drag,
    start,
    closeMenu,
    onKeyDown,
  } = useListsEditing(lists, onDone);
  const key = {
    ctrl: t("common.keyCtrl"),
    alt: t("common.keyAlt"),
    escape: t("common.keyEscape"),
    delete: t("common.keyDelete"),
  };

  // KSV-030: the keys of the dialog, in the order of its spec.
  useShortcuts({
    title: t("accounts.lists"),
    keys: [
      { keys: ["←", "→"], label: t("accounts.shortcutTab") },
      { keys: [key.ctrl, "N"], label: t(TABS[tab].add) },
      { keys: ["F2"], label: t("accounts.menuRename") },
      { keys: [t("common.keyEnter")], label: t("accounts.shortcutKeepName") },
      { keys: [key.delete], label: t("accounts.menuDelete") },
      { keys: [key.alt, "↑", "↓"], label: t("accounts.shortcutMoveGroup") },
      { keys: [key.escape], label: t("accounts.shortcutDropName") },
      { keys: [key.escape], label: t("common.done") },
    ],
    shared: [{ keys: ["↑", "↓"], label: t("accounts.shortcutSelectItem") }],
  });

  function menuFor(item: Item): MenuEntry[] {
    const index = items.indexOf(item);
    const entries: MenuEntry[] = [
      {
        id: "rename",
        label: t("accounts.menuRename"),
        keys: ["F2"],
        choose: () => startRenaming(item),
      },
    ];
    if (groups) {
      entries.push(
        "separator",
        {
          id: "up",
          label: t("accounts.menuMoveUp"),
          keys: [key.alt, "↑"],
          disabled: index <= 0,
          choose: () => reorder(item, -1),
        },
        {
          id: "down",
          label: t("accounts.menuMoveDown"),
          keys: [key.alt, "↓"],
          disabled: index >= items.length - 1,
          choose: () => reorder(item, 1),
        },
      );
    }
    entries.push("separator", {
      id: "delete",
      label: t("accounts.menuDelete"),
      keys: [key.delete],
      danger: true,
      choose: () => void once(() => remove(item)),
    });
    return entries;
  }

  const typed = (
    <ListsNameField
      typing={typing}
      setTyping={setTyping}
      keep={() => void once(keep)}
      drop={drop}
      escapeKey={key.escape}
    />
  );

  const dragged = drag ? items.find((item) => item.id === drag.id) : undefined;
  const line = (
    <li aria-hidden id="accounts-lists-drop-line" className="relative h-0">
      <div className="absolute -top-px right-2 left-2 h-0.5 rounded-full bg-accent" />
    </li>
  );

  return (
    <Dialog
      id="accounts-lists-dialog"
      title={t("accounts.lists")}
      size="wide"
      onKeyDown={onKeyDown}
      actions={
        // UXC-010: the dialog opens on its list.
        <KeyTip label={t("common.done")} keys={[key.escape]}>
          <Button id="accounts-lists-done" onClick={onDone} autoFocus>
            {t("common.done")}
          </Button>
        </KeyTip>
      }
    >
      <div role="tablist" className="flex gap-1">
        {TABS.map((each, index) => (
          <PlainButton
            key={each.kind}
            id={`accounts-lists-tab-${each.kind}`}
            type="button"
            role="tab"
            aria-selected={index === tab}
            onClick={() => show(index)}
            className={`h-[30px] rounded-full px-3 ${index === tab ? "bg-accent-soft font-semibold text-text" : "text-muted hover:text-text"}`}
          >
            {t(each.label)}
          </PlainButton>
        ))}
      </div>
      {read && items.length === 0 && !typing && (
        <p className="text-center text-muted">{t(TABS[tab].empty)}</p>
      )}
      {(reading === "loading" || retrying) && (
        <p className="text-center text-muted">{t("common.loading")}</p>
      )}
      {reading === "failed" && !retrying && (
        <div className="flex flex-col items-center gap-3">
          <p className="font-semibold">{t("common.loadFailed")}</p>
          <Button id="accounts-lists-retry" onClick={() => void retry()}>
            {t("common.tryAgain")}
          </Button>
        </div>
      )}
      {read && (
        <ul
          id="accounts-lists-items"
          ref={list}
          aria-label={t(TABS[tab].label)}
          className="-mx-2 select-none"
        >
          {drag?.inside && drag.above === null && line}
          {items.map((item, index) => {
            const on = index === selected && !typing;
            return (
              <Fragment key={item.id}>
                <ListsItemRow
                  item={item}
                  index={index}
                  on={on}
                  kind={kind}
                  groups={groups}
                  typing={typing}
                  typed={typed}
                  menuOpen={menu?.item.id === item.id}
                  dragged={drag?.id === item.id}
                  select={select}
                  startRenaming={startRenaming}
                  setMenu={setMenu}
                  start={start}
                />
                {drag?.inside && drag.above === item.id && line}
              </Fragment>
            );
          })}
          {typing && typing.id === null && (
            <li
              id="accounts-lists-item-new"
              aria-current="true"
              className="flex h-row items-center px-2"
            >
              {typed}
            </li>
          )}
          {!typing && (
            <li className="flex h-row items-center px-2.5">
              <KeyTip label={t(TABS[tab].add)} keys={[key.ctrl, "N"]}>
                <PlainButton
                  id="accounts-lists-add"
                  type="button"
                  onClick={startAdding}
                  className="flex items-center gap-2 text-muted hover:text-text"
                >
                  <span
                    aria-hidden
                    className="grid h-5 w-5 place-items-center rounded-full bg-accent-soft text-accent"
                  >
                    <Plus size={12} strokeWidth={2.5} />
                  </span>
                  {t(TABS[tab].add)}
                </PlainButton>
              </KeyTip>
            </li>
          )}
        </ul>
      )}
      {message && (
        <p role="alert" className="rounded-ui bg-negative/10 px-3 py-2.5 text-negative">
          {message}
        </p>
      )}
      {drag && dragged && (
        <div
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="pointer-events-none fixed z-30 flex h-row items-center gap-2 rounded-ui border-2 border-accent bg-raised px-3 shadow-xl"
        >
          <span className="text-muted">⠿</span> {dragged.name}
        </div>
      )}
      {menu && (
        <Menu
          label={menu.item.name}
          id="accounts-lists-menu"
          entries={menuFor(menu.item)}
          at={menu.at}
          onClose={closeMenu}
        />
      )}
    </Dialog>
  );
}
