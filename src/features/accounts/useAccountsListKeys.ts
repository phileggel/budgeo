import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId, AccountOverview } from "../../bindings";
import { useDialogOpen } from "../../ui/Dialog";
import { useShortcuts } from "../../ui/shortcuts";
import type { Drag } from "../../ui/useDragReorder";
import type { Open } from "./useAccountsListActions";

/** The controls Enter acts on by itself. */
const CONTROLS = "button, a, input, select, textarea";

/** The list's keys, and the keyboard help that names them (ACV, KSV-030). */
export function useAccountsListKeys({
  open,
  drag,
  current,
  ids,
  allAccounts,
  keyName,
  startNew,
  move,
  closeOrReopen,
  onOpen,
  setMessage,
  setShowClosed,
  setSelected,
  setOpen,
}: {
  open: Open;
  drag: Drag | null;
  current: AccountOverview | null;
  ids: string[];
  allAccounts: AccountOverview[];
  keyName: { ctrl: string; alt: string; enter: string };
  startNew: () => void;
  move: (account: AccountOverview, step: -1 | 1) => void;
  closeOrReopen: (account: AccountOverview) => void;
  onOpen: (accountId: AccountId) => void;
  setMessage: (message: string | null) => void;
  setShowClosed: (showClosed: boolean | ((was: boolean) => boolean)) => void;
  setSelected: (id: string | null) => void;
  setOpen: (open: Open) => void;
}) {
  const { t } = useTranslation();
  const dialogOpen = useDialogOpen();

  useEffect(() => {
    if (open || dialogOpen || drag) return;
    function onKey(event: KeyboardEvent) {
      // KSV-040: the keyboard help changes nothing in the view, its message included.
      if (event.key === "F1") return;
      const key = event.key.toLowerCase();
      // UXC-240: the view's message stays until the next key.
      setMessage(null);
      const handled = () => {
        event.preventDefault();
        setMessage(null);
      };
      if (event.ctrlKey && key === "n") {
        handled();
        startNew();
      } else if (event.ctrlKey && key === "h") {
        handled();
        setShowClosed((was) => !was);
      } else if (event.ctrlKey && key === "l") {
        handled();
        setOpen({ kind: "lists" });
      } else if (event.altKey && (key === "arrowup" || key === "arrowdown")) {
        handled();
        if (current) move(current, key === "arrowup" ? -1 : 1);
      } else if (
        (key === "arrowup" || key === "arrowdown") &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.shiftKey
      ) {
        handled();
        const index = current ? ids.indexOf(current.account_id) : -1;
        const next =
          key === "arrowup" ? Math.max(0, index - 1) : Math.min(ids.length - 1, index + 1);
        if (ids[next]) setSelected(ids[next]);
      } else if (event.key === "F2") {
        handled();
        if (current) setOpen({ kind: "edit", account: current });
      } else if (event.ctrlKey && key === "w") {
        handled();
        if (current) closeOrReopen(current);
      } else if (event.ctrlKey && key === "u") {
        handled();
        // ACV-670: it does nothing on another account type.
        if (current?.account_type === "investment") setOpen({ kind: "value", account: current });
      } else if (
        event.key === "Enter" &&
        !event.ctrlKey &&
        !event.altKey &&
        !event.metaKey &&
        !event.shiftKey &&
        // A focused control does what Enter does on it.
        !(event.target as HTMLElement).closest?.(CONTROLS)
      ) {
        // ACV-500: Enter opens the selected account's transactions.
        handled();
        if (current) onOpen(current.account_id);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    open,
    dialogOpen,
    drag,
    current,
    ids,
    startNew,
    move,
    closeOrReopen,
    onOpen,
    setMessage,
    setShowClosed,
    setSelected,
    setOpen,
  ]);

  // KSV-030: the keys that act in the view's state, in the order of its spec.
  const some = allAccounts.length > 0;
  useShortcuts({
    title: t("accounts.title"),
    keys: [
      ...(some ? [{ keys: [keyName.ctrl, "H"], label: t("accounts.showClosed") }] : []),
      { keys: [keyName.ctrl, "N"], label: t("accounts.newAccount") },
      ...(some
        ? [
            { keys: ["F2"], label: t("accounts.menuChange") },
            { keys: [keyName.ctrl, "W"], label: t("accounts.shortcutClose") },
            { keys: [keyName.alt, "↑", "↓"], label: t("accounts.shortcutMove") },
          ]
        : []),
      { keys: [keyName.ctrl, "L"], label: t("accounts.lists") },
      ...(some ? [{ keys: [keyName.enter], label: t("accounts.menuTransactions") }] : []),
      ...(current?.account_type === "investment"
        ? [{ keys: [keyName.ctrl, "U"], label: t("accounts.shortcutValue") }]
        : []),
    ],
    shared: some ? [{ keys: ["↑", "↓"], label: t("accounts.shortcutSelect") }] : [],
  });
}
