import { type RefObject, useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview } from "../../bindings";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { useAccountWrites } from "./useAccounts";

export type Open =
  | { kind: "new" }
  | { kind: "edit"; account: AccountOverview }
  | { kind: "close"; account: AccountOverview }
  | { kind: "value"; account: AccountOverview }
  | { kind: "lists" }
  | { kind: "menu"; account: AccountOverview; at: { x: number; y: number } }
  | null;

/** What the list's keys, menu and gestures do to its accounts (ACV). */
export function useAccountsListActions({
  lists,
  shown,
  table,
  setMessage,
  setOpen,
  setSelected,
}: {
  lists: AccountLists;
  shown: AccountOverview[];
  table: RefObject<HTMLTableSectionElement | null>;
  setMessage: (message: string | null) => void;
  setOpen: (open: Open | ((was: Open) => Open)) => void;
  setSelected: (id: string | null) => void;
}) {
  const { t } = useTranslation();
  const writes = useAccountWrites();

  // The core's changes bring the view up to date (ADR-002); a change not made says so.
  const change = useCallback(
    async (run: () => Promise<{ key: string } | null>) => {
      const failure = await run();
      if (failure) setMessage(t(failure.key));
    },
    [t, setMessage],
  );

  const startNew = useCallback(() => {
    if (lists.account_groups.length === 0) setMessage(t("accounts.noGroup"));
    else setOpen({ kind: "new" });
  }, [lists, t, setMessage, setOpen]);

  /** The account shown just before or after this one in its group (ACV-120, UXC-120). */
  const neighbour = useCallback(
    (account: AccountOverview, step: -1 | 1) => {
      const mates = shown.filter((a) => a.account_group_id === account.account_group_id);
      return mates[mates.indexOf(account) + step] ?? null;
    },
    [shown],
  );

  const move = useCallback(
    (account: AccountOverview, step: -1 | 1) => {
      const other = neighbour(account, step);
      if (other) void change(() => writes.reorderAccount(account.account_id, other.position));
    },
    [neighbour, change, writes],
  );

  const closeOrReopen = useCallback(
    (account: AccountOverview) => {
      if (account.account_state === "open") setOpen({ kind: "close", account });
      else void change(() => writes.reopenAccount(account.account_id));
    },
    [change, writes, setOpen],
  );

  // UXC-460: dropped just after the account shown above, or first in its group.
  const drop = useCallback(
    (id: string, aboveId: string | null) => {
      const account = shown.find((a) => a.account_id === id);
      if (!account) return;
      setSelected(id);
      // Dropped where it is shown already, hidden accounts aside, it changes nothing.
      const mates = shown.filter((a) => a.account_group_id === account.account_group_id);
      const before = mates[mates.indexOf(account) - 1]?.account_id ?? null;
      if (before === aboveId) return;
      const above = aboveId === null ? null : (shown.find((a) => a.account_id === aboveId) ?? null);
      const position = droppedPosition(account.position, above);
      if (position !== null) void change(() => writes.reorderAccount(id, position));
    },
    [shown, change, writes, setSelected],
  );
  const { drag, start } = useDragReorder(table, drop);
  const closeMenu = useCallback(
    () => setOpen((was) => (was?.kind === "menu" ? null : was)),
    [setOpen],
  );

  return { writes, change, startNew, neighbour, move, closeOrReopen, drag, start, closeMenu };
}
