import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists } from "../../bindings";
import { swallowNextClick } from "../../ui/clicks";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { type Item, itemsOf, TABS, type Typing } from "./ListsItems";
import { type ListFailure, useListWrites, usePaymentMethods } from "./useAccounts";

/**
 * The state of the lists dialog and its changes: the tab and the item shown, the name typed in
 * place, the message, the menu and the drag, with the keys that act on them.
 */
export function useListsEditing(lists: AccountLists, onDone: () => void) {
  const { t, i18n } = useTranslation();
  const writes = useListWrites();
  const paymentMethods = usePaymentMethods();
  const [tab, setTab] = useState(0);
  const [selected, setSelected] = useState(0);
  const [typing, setTyping] = useState<Typing | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [retrying, setRetrying] = useState(false);
  const [menu, setMenu] = useState<{ item: Item; at: { x: number; y: number } } | null>(null);
  const list = useRef<HTMLUListElement>(null);
  const kind = TABS[tab].kind;
  const groups = kind === "account_groups";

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

  return {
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
  };
}
