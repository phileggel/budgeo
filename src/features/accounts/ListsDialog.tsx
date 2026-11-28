import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountsError } from "../../bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Kbd } from "../../ui/Kbd";
import { byName, type ListKind, refusalMessage } from "./presenter";
import { useAccountActions } from "./useAccounts";

type Item = { id: string; name: string; account_count: number };

const TABS: { kind: ListKind; label: string; empty: string }[] = [
  { kind: "account_groups", label: "accounts.tabGroups", empty: "accounts.emptyGroups" },
  { kind: "banks", label: "accounts.tabBanks", empty: "accounts.emptyBanks" },
  { kind: "holders", label: "accounts.tabHolders", empty: "accounts.emptyHolders" },
];

/**
 * The lists dialog: account groups, banks and holders (ACV-130 to ACV-180, ACV-370,
 * ACV-380; UXC-130, UXC-150 to UXC-180). Its changes apply at once; it reads the lists
 * again after each.
 */
export function ListsDialog({
  lists,
  onChanged,
  onDone,
}: {
  lists: AccountLists;
  onChanged: () => Promise<void>;
  onDone: () => void;
}) {
  const { t, i18n } = useTranslation();
  const gateway = useAccountActions();
  const actions = {
    account_groups: {
      create: gateway.createAccountGroup,
      rename: gateway.renameAccountGroup,
      remove: gateway.deleteAccountGroup,
    },
    banks: { create: gateway.createBank, rename: gateway.renameBank, remove: gateway.deleteBank },
    holders: {
      create: gateway.createHolder,
      rename: gateway.renameHolder,
      remove: gateway.deleteHolder,
    },
  };
  const [tab, setTab] = useState(0);
  const [selected, setSelected] = useState(0);
  const [typing, setTyping] = useState<{ id: string | null; text: string } | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const kind = TABS[tab].kind;

  const items: Item[] =
    kind === "account_groups"
      ? lists.account_groups.map((g) => ({
          id: g.account_group_id,
          name: g.name,
          account_count: g.account_count,
        }))
      : byName(
          kind === "banks"
            ? lists.banks.map((b) => ({
                id: b.bank_id,
                name: b.name,
                account_count: b.account_count,
              }))
            : lists.holders.map((h) => ({
                id: h.holder_id,
                name: h.name,
                account_count: h.account_count,
              })),
          i18n.language,
        );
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

  async function keep() {
    if (!typing) return;
    try {
      const id =
        typing.id === null
          ? await actions[kind].create(typing.text)
          : (await actions[kind].rename(typing.id, typing.text), typing.id);
      setTyping(null);
      setMessage(null);
      setFollow(id);
      await onChanged();
    } catch (error) {
      const refused = error as AccountsError;
      setMessage(
        refused.code === "refused"
          ? t(refusalMessage(refused.refusals[0], kind))
          : t("conventions.changeFailed"),
      );
    }
  }

  async function remove(item: Item) {
    try {
      await actions[kind].remove(item.id);
      setMessage(null);
      await onChanged();
      setSelected((index) => Math.max(0, Math.min(index, items.length - 2)));
    } catch (error) {
      const refused = error as AccountsError;
      setMessage(
        refused.code === "in_use"
          ? t("accounts.inUse", { name: item.name, count: refused.account_count })
          : t("conventions.changeFailed"),
      );
    }
  }

  async function reorder(item: Item, step: number) {
    const position = selected + 1 + step;
    if (position < 1 || position > items.length) return;
    try {
      await gateway.reorderAccountGroup(item.id, position);
      await onChanged();
      setSelected(position - 1);
    } catch {
      setMessage(t("conventions.changeFailed"));
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (typing) {
      // UXC-160: while a name is typed, only Enter and Escape act on the list.
      if (event.key === "Enter") {
        event.preventDefault();
        void once(keep);
      } else if (event.key === "Escape") {
        event.preventDefault();
        setTyping(null);
        setMessage(null);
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
      if (kind === "account_groups" && current)
        void once(() => reorder(current, event.key === "ArrowUp" ? -1 : 1));
    } else if (event.key === "ArrowUp") {
      handled();
      setSelected((index) => Math.max(0, index - 1));
      setMessage(null);
    } else if (event.key === "ArrowDown") {
      handled();
      setSelected((index) => Math.min(items.length - 1, index + 1));
      setMessage(null);
    } else if (event.key.toLowerCase() === "n" && event.ctrlKey) {
      handled();
      setMessage(null);
      setTyping({ id: null, text: "" });
    } else if (event.key === "F2" && current) {
      handled();
      setMessage(null);
      setTyping({ id: current.id, text: current.name });
    } else if (event.key === "Delete" && current) {
      handled();
      void once(() => remove(current));
    }
  }

  const typed = (
    <input
      id="accounts-lists-name"
      aria-label={t("accounts.fieldName")}
      className="h-6 flex-1 rounded-ui border border-accent bg-surface px-1.5 outline-2 outline-accent-soft"
      value={typing?.text ?? ""}
      onChange={(e) => typing && setTyping({ ...typing, text: e.target.value })}
      // biome-ignore lint/a11y/noAutofocus: a name typed in place has the focus (UXC-150)
      autoFocus
    />
  );

  return (
    <Dialog
      id="accounts-lists-dialog"
      title={t("accounts.lists")}
      width={720}
      onKeyDown={onKeyDown}
      actions={
        <div className="flex w-full items-center justify-between">
          <span className="flex gap-3 text-xs text-muted">
            <span>
              <Kbd>←</Kbd> <Kbd>→</Kbd> {t("accounts.keyTab")}
            </span>
            <span>
              <Kbd>{t("conventions.keyCtrl")}</Kbd> <Kbd>N</Kbd> {t("accounts.keyAdd")}
            </span>
            <span>
              <Kbd>F2</Kbd> {t("accounts.keyRename")}
            </span>
            {kind === "account_groups" && (
              <span>
                <Kbd>{t("conventions.keyAlt")}</Kbd> <Kbd>↑</Kbd> <Kbd>↓</Kbd>{" "}
                {t("accounts.keyMove")}
              </span>
            )}
            <span>
              <Kbd>{t("conventions.keyDelete")}</Kbd> {t("accounts.keyDelete")}
            </span>
          </span>
          {/* biome-ignore lint/a11y/noAutofocus: the dialog opens on its list (UXC-010) */}
          <Button id="accounts-lists-done" onClick={onDone} autoFocus>
            {t("conventions.done")} <Kbd>{t("conventions.keyEscape")}</Kbd>
          </Button>
        </div>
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
      {items.length === 0 && !typing ? (
        <p className="rounded-ui border border-dashed border-line-strong p-4 text-center text-muted">
          {t(TABS[tab].empty)}
        </p>
      ) : (
        <ul
          id="accounts-lists-items"
          aria-label={t(TABS[tab].label)}
          className="rounded-ui border border-line"
        >
          {items.map((item, index) => (
            <li
              key={item.id}
              aria-current={index === selected && !typing ? "true" : undefined}
              className={`flex h-[30px] items-center gap-2.5 border-b border-line px-2.5 last:border-b-0 ${index === selected && !typing ? "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]" : ""}`}
            >
              {kind === "account_groups" && (
                <span className="w-4 font-mono text-xs text-muted">{index + 1}</span>
              )}
              {typing?.id === item.id ? typed : <span className="flex-1">{item.name}</span>}
              <span className="text-xs text-muted">
                {t("accounts.accountCount", { count: item.account_count })}
              </span>
            </li>
          ))}
          {typing && typing.id === null && (
            <li aria-current="true" className="flex h-[30px] items-center gap-2.5 px-2.5">
              {typed}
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
    </Dialog>
  );
}
