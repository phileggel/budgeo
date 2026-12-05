import { Fragment, type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists } from "../../bindings";
import { Button } from "../../ui/Button";
import { swallowNextClick } from "../../ui/clicks";
import { Dialog } from "../../ui/Dialog";
import { DragHandle } from "../../ui/DragHandle";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { MoreMark } from "../../ui/MoreMark";
import { KEEPS_TYPING, useShortcuts } from "../../ui/shortcuts";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { byName } from "../shared/lists";
import type { ListKind } from "./presenter";
import {
  type ListFailure,
  type PaymentMethodsState,
  useListWrites,
  usePaymentMethods,
} from "./useAccounts";

/** An item of a tab, with the number of accounts, or of transactions, that use it. */
type Item = { id: string; name: string; count: number };

const TABS: { kind: ListKind; label: string; empty: string; add: string }[] = [
  {
    kind: "account_groups",
    label: "accounts.tabGroups",
    empty: "accounts.emptyGroups",
    add: "accounts.addGroup",
  },
  {
    kind: "banks",
    label: "accounts.tabBanks",
    empty: "accounts.emptyBanks",
    add: "accounts.addBank",
  },
  {
    kind: "holders",
    label: "accounts.tabHolders",
    empty: "accounts.emptyHolders",
    add: "accounts.addHolder",
  },
  {
    kind: "payment_methods",
    label: "accounts.tabPaymentMethods",
    empty: "accounts.emptyPaymentMethods",
    add: "accounts.addPaymentMethod",
  },
];

/**
 * A tab's items: the account groups in their positions; the banks, holders and payment methods
 * by name (UXC-140, ACV-550).
 */
function itemsOf(
  kind: ListKind,
  lists: AccountLists,
  paymentMethods: PaymentMethodsState,
  language: string,
): Item[] {
  switch (kind) {
    case "account_groups":
      return lists.account_groups.map((g) => ({
        id: g.account_group_id,
        name: g.name,
        count: g.account_count,
      }));
    case "banks":
      return byName(
        lists.banks.map((b) => ({ id: b.bank_id, name: b.name, count: b.account_count })),
        language,
      );
    case "holders":
      return byName(
        lists.holders.map((h) => ({ id: h.holder_id, name: h.name, count: h.account_count })),
        language,
      );
    case "payment_methods":
      return paymentMethods.status === "ready"
        ? byName(
            paymentMethods.methods.map((m) => ({
              id: m.payment_method_id,
              name: m.name,
              count: m.transaction_count,
            })),
            language,
          )
        : [];
  }
}

/** The words that count what uses an item: accounts, or transactions for a payment method. */
function countKey(kind: ListKind): string {
  return kind === "payment_methods" ? "accounts.transactionCount" : "accounts.accountCount";
}

/**
 * The lists dialog: account groups, banks, holders and payment methods (ACV-130 to ACV-200,
 * ACV-370, ACV-380, ACV-440 to ACV-490, ACV-530 to ACV-550; UXC-130, UXC-150 to UXC-180,
 * UXC-350 to UXC-500). Its changes apply at once; the core's changes bring the lists up to date
 * (ADR-002).
 */
export function ListsDialog({ lists, onDone }: { lists: AccountLists; onDone: () => void }) {
  const { t, i18n } = useTranslation();
  const writes = useListWrites();
  const paymentMethods = usePaymentMethods();
  const [tab, setTab] = useState(0);
  const [selected, setSelected] = useState(0);
  const [typing, setTyping] = useState<{ id: string | null; text: string } | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [retrying, setRetrying] = useState(false);
  const [menu, setMenu] = useState<{ item: Item; at: { x: number; y: number } } | null>(null);
  const list = useRef<HTMLUListElement>(null);
  const kind = TABS[tab].kind;
  const groups = kind === "account_groups";
  const key = {
    ctrl: t("conventions.keyCtrl"),
    alt: t("conventions.keyAlt"),
    escape: t("conventions.keyEscape"),
    delete: t("conventions.keyDelete"),
  };

  // The tab "Payment methods" reads its own items: loading or failed, it shows no list.
  const reading = kind === "payment_methods" ? paymentMethods.status : "ready";
  const read = reading === "ready";
  const items = itemsOf(kind, lists, paymentMethods, i18n.language);
  async function retry() {
    if (paymentMethods.status !== "failed") return;
    setRetrying(true);
    try {
      await paymentMethods.retry();
    } finally {
      setRetrying(false);
      // The button "Try again" is gone: the dialog keeps the focus, on "Done" (UXC-010).
      document.getElementById("accounts-lists-done")?.focus();
    }
  }
  const current = items[Math.min(selected, items.length - 1)];
  // One change at a time; the item kept or added is selected once the lists show it.
  const busy = useRef(false);
  const [follow, setFollow] = useState<string | null>(null);
  const itemIds = items.map((item) => item.id).join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: itemIds stands for items
  useEffect(() => {
    if (follow === null) return;
    const index = items.findIndex((item) => item.id === follow);
    if (index >= 0) {
      setSelected(index);
      setFollow(null);
    }
  }, [itemIds, follow]);

  async function once(run: () => Promise<void>) {
    if (busy.current) return;
    busy.current = true;
    try {
      await run();
    } finally {
      busy.current = false;
    }
  }

  function show(next: number) {
    setTab(Math.max(0, Math.min(TABS.length - 1, next)));
    setSelected(0);
    setMessage(null);
  }

  function select(index: number) {
    setSelected(index);
    setMessage(null);
  }

  async function keep() {
    if (!typing) return;
    let id = typing.id;
    let failure: ListFailure = null;
    if (id === null) {
      const created = await writes.create(kind, typing.text);
      if (created.made) id = created.id;
      else failure = created.failure;
    } else {
      failure = await writes.rename(kind, id, typing.text);
    }
    if (failure || id === null) {
      if (failure) setMessage(t(failure.key, failure.values ?? {}));
      return;
    }
    setTyping(null);
    setMessage(null);
    setFollow(id);
  }

  function drop() {
    setTyping(null);
    setMessage(null);
  }

  // UXC-480: while a name is typed in place, a click anywhere outside it keeps it, as Enter
  // does, and nothing else; the "✕" and the keyboard help are the exceptions (UXC-500, UXC-530).
  const typingNow = typing !== null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: keep reads the name typed now
  useEffect(() => {
    if (!typingNow) return;
    function down(event: MouseEvent) {
      const target = event.target as HTMLElement;
      if (target.id === "accounts-lists-name" || target.closest("[data-keeps-typing]")) return;
      event.preventDefault();
      event.stopPropagation();
      swallowNextClick();
      void once(keep);
    }
    window.addEventListener("mousedown", down, true);
    return () => window.removeEventListener("mousedown", down, true);
  }, [typingNow, typing?.text]);

  async function remove(item: Item) {
    const failure = await writes.remove(kind, item.id, item.name);
    if (failure) {
      setMessage(t(failure.key, failure.values ?? {}));
      return;
    }
    setMessage(null);
    setSelected((index) => Math.max(0, Math.min(index, items.length - 2)));
  }

  async function reorderTo(item: Item, position: number) {
    const failure = await writes.reorder(item.id, position);
    // The item stays selected once the lists show it in its new place.
    if (failure) setMessage(t(failure.key));
    else setFollow(item.id);
  }

  function reorder(item: Item, step: number) {
    const position = items.indexOf(item) + 1 + step;
    if (position < 1 || position > items.length) return;
    void once(() => reorderTo(item, position));
  }

  function startAdding() {
    setMessage(null);
    setTyping({ id: null, text: "" });
  }

  function startRenaming(item: Item) {
    setMessage(null);
    setTyping({ id: item.id, text: item.name });
  }

  // UXC-460 on the tab "Groups": dropped just after the group shown above it (ACV-490).
  function dropped(id: string, aboveId: string | null) {
    const index = items.findIndex((item) => item.id === id);
    const item = items[index];
    if (!item) return;
    const aboveIndex = aboveId === null ? -1 : items.findIndex((i) => i.id === aboveId);
    const position = droppedPosition(
      index + 1,
      aboveIndex < 0 ? null : { position: aboveIndex + 1 },
    );
    setSelected(index);
    setMessage(null);
    if (position !== null) void once(() => reorderTo(item, position));
  }
  const { drag, start } = useDragReorder(list, dropped);
  const closeMenu = useCallback(() => setMenu(null), []);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (typing) {
      // UXC-160: while a name is typed in place, only Enter and Escape act on the list.
      if (event.key === "Enter") {
        event.preventDefault();
        void once(keep);
      } else if (event.key === "Escape") {
        event.preventDefault();
        drop();
      }
      return;
    }
    const handled = () => event.preventDefault();
    if (event.key === "Escape") {
      handled();
      onDone();
    } else if (event.key === "ArrowLeft") {
      handled();
      show(tab - 1);
    } else if (event.key === "ArrowRight") {
      handled();
      show(tab + 1);
    } else if ((event.key === "ArrowUp" || event.key === "ArrowDown") && event.altKey) {
      handled();
      if (groups && current) reorder(current, event.key === "ArrowUp" ? -1 : 1);
    } else if (event.key === "ArrowUp") {
      handled();
      select(Math.max(0, selected - 1));
    } else if (event.key === "ArrowDown") {
      handled();
      select(Math.min(items.length - 1, selected + 1));
    } else if (event.key.toLowerCase() === "n" && event.ctrlKey) {
      handled();
      if (read) startAdding();
    } else if (event.key === "F2" && current) {
      handled();
      startRenaming(current);
    } else if (event.key === "Delete" && current) {
      handled();
      void once(() => remove(current));
    }
  }

  // KSV-030: the keys of the dialog, in the order of its spec.
  useShortcuts({
    title: t("accounts.lists"),
    keys: [
      { keys: ["←", "→"], label: t("accounts.shortcutTab") },
      { keys: [key.ctrl, "N"], label: t(TABS[tab].add) },
      { keys: ["F2"], label: t("accounts.menuRename") },
      { keys: [t("conventions.keyEnter")], label: t("accounts.shortcutKeepName") },
      { keys: [key.delete], label: t("accounts.menuDelete") },
      { keys: [key.alt, "↑", "↓"], label: t("accounts.shortcutMoveGroup") },
      { keys: [key.escape], label: t("accounts.shortcutDropName") },
      { keys: [key.escape], label: t("conventions.done") },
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
    // UXC-480: a click outside the name typed in place keeps it, as Enter does.
    <span className="flex flex-1 items-center rounded-ui border border-accent bg-surface outline-2 outline-accent-soft">
      <input
        id="accounts-lists-name"
        aria-label={t("accounts.fieldName")}
        className="h-6 flex-1 bg-transparent px-1.5 outline-none"
        value={typing?.text ?? ""}
        onChange={(e) => typing && setTyping({ ...typing, text: e.target.value })}
        onKeyDown={(e) => {
          // UXC-160: Tab edits nothing and leaves nothing while a name is typed in place.
          if (e.key === "Tab") {
            e.preventDefault();
            e.stopPropagation();
          }
        }}
        onBlur={(e) => {
          // The "✕" drops it (UXC-500); the keyboard help leaves it typed (UXC-530).
          if (e.relatedTarget?.closest("[data-keeps-typing]")) return;
          void once(keep);
        }}
        // biome-ignore lint/a11y/noAutofocus: a name typed in place has the focus (UXC-150)
        autoFocus
      />
      <KeyTip label={t("conventions.dropName")} keys={[key.escape]}>
        <button
          id="accounts-lists-drop"
          type="button"
          {...KEEPS_TYPING}
          aria-label={t("conventions.dropName")}
          onMouseDown={(e) => e.preventDefault()}
          onClick={drop}
          className="grid h-6 w-6 place-items-center text-muted hover:text-text"
        >
          ✕
        </button>
      </KeyTip>
    </span>
  );

  const dragged = drag ? items.find((item) => item.id === drag.id) : undefined;
  const line = (
    <li aria-hidden id="accounts-lists-drop-line" className="relative h-0">
      <div className="absolute -top-px right-0 left-2 h-0.5 bg-accent" />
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
        <KeyTip label={t("conventions.done")} keys={[key.escape]}>
          <Button id="accounts-lists-done" onClick={onDone} autoFocus>
            {t("conventions.done")}
          </Button>
        </KeyTip>
      }
    >
      <div role="tablist" className="-mx-4 -mt-4 flex gap-0.5 border-b border-line px-4">
        {TABS.map((each, index) => (
          <button
            key={each.kind}
            id={`accounts-lists-tab-${each.kind}`}
            type="button"
            role="tab"
            aria-selected={index === tab}
            onClick={() => show(index)}
            className={`-mb-px border-b-2 px-2.5 py-2 ${index === tab ? "border-accent font-semibold text-text" : "border-transparent text-muted"}`}
          >
            {t(each.label)}
          </button>
        ))}
      </div>
      {read && items.length === 0 && !typing && (
        <p className="text-center text-muted">{t(TABS[tab].empty)}</p>
      )}
      {(reading === "loading" || retrying) && (
        <p className="text-center text-muted">{t("conventions.loading")}</p>
      )}
      {reading === "failed" && !retrying && (
        <div className="flex flex-col items-center gap-3">
          <p className="font-semibold">{t("conventions.loadFailed")}</p>
          <Button id="accounts-lists-retry" onClick={() => void retry()}>
            {t("conventions.tryAgain")}
          </Button>
        </div>
      )}
      {read && (
        <ul
          id="accounts-lists-items"
          ref={list}
          aria-label={t(TABS[tab].label)}
          className="rounded-ui border border-line select-none"
        >
          {drag?.inside && drag.above === null && line}
          {items.map((item, index) => {
            const on = index === selected && !typing;
            return (
              <Fragment key={item.id}>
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
                  className={`group flex h-[30px] items-center gap-2.5 border-b border-line px-2.5 ${on ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : ""} ${drag?.id === item.id ? "opacity-40" : ""}`}
                >
                  {groups && (
                    <DragHandle
                      label={t("conventions.dragHandle")}
                      selected={on}
                      onStart={(event) => {
                        if (typing) return;
                        select(index);
                        start(item.id, "lists", event);
                      }}
                    />
                  )}
                  {groups && <span className="w-4 font-mono text-xs text-muted">{index + 1}</span>}
                  {typing?.id === item.id ? typed : <span className="flex-1">{item.name}</span>}
                  <span className="text-xs text-muted">
                    {t(countKey(kind), { count: item.count })}
                  </span>
                  <MoreMark
                    id={`accounts-lists-item-${item.id}-more`}
                    label={t("conventions.moreActions")}
                    selected={on}
                    open={menu?.item.id === item.id}
                    onOpen={(event) => {
                      if (typing) return;
                      select(index);
                      const rect = event.currentTarget.getBoundingClientRect();
                      setMenu({ item, at: { x: rect.right - 240, y: rect.bottom + 4 } });
                    }}
                  />
                </li>
                {drag?.inside && drag.above === item.id && line}
              </Fragment>
            );
          })}
          {typing && typing.id === null && (
            <li
              id="accounts-lists-item-new"
              aria-current="true"
              className="flex h-[30px] items-center gap-2.5 border-b border-line px-2.5"
            >
              {typed}
            </li>
          )}
          {!typing && (
            <li className="flex h-[30px] items-center px-2.5">
              <KeyTip label={t(TABS[tab].add)} keys={[key.ctrl, "N"]}>
                <button
                  id="accounts-lists-add"
                  type="button"
                  onClick={startAdding}
                  className="flex items-center gap-2 text-muted hover:text-text"
                >
                  <span
                    aria-hidden
                    className="grid h-5 w-5 place-items-center rounded-ui border border-dashed border-line-strong"
                  >
                    +
                  </span>
                  {t(TABS[tab].add)}
                </button>
              </KeyTip>
            </li>
          )}
        </ul>
      )}
      {message && (
        <p
          role="alert"
          className="rounded-ui border border-negative bg-negative/10 px-2.5 py-2 text-negative"
        >
          {message}
        </p>
      )}
      {drag && dragged && (
        <div
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="pointer-events-none fixed z-30 flex h-[30px] items-center gap-2 rounded-ui border border-accent bg-surface px-3 shadow-xl"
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
