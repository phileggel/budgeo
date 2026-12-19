import { type RefObject, useEffect, useMemo, useRef } from "react";
import type { AccountsOverview } from "../../bindings";
import { nextSelection } from "../../ui/lists";
import { useSelectedInSight } from "../../ui/useSelectedInSight";
import { shownAccounts, shownGroups } from "./presenter";

/** The accounts the list shows, and the one selected among them (ACV). */
export function useAccountsListSelection({
  overview,
  showClosed,
  selected,
  setSelected,
  pending,
}: {
  overview: AccountsOverview;
  showClosed: boolean;
  selected: string | null;
  setSelected: (id: string | null) => void;
  pending: RefObject<string | null>;
}) {
  const groups = useMemo(() => shownGroups(overview, showClosed), [overview, showClosed]);
  const shown = useMemo(() => shownAccounts(groups), [groups]);
  const ids = shown.map((account) => account.account_id);
  const previous = useRef<string[]>([]);
  const idsKey = ids.join(",");

  // UXC-090, UXC-100: the selection follows the list as it changes; a new account is
  // selected once the list shows it (ACV-040).
  let effective = selected;
  if (pending.current && ids.includes(pending.current)) {
    effective = pending.current;
  } else if (effective === null || !ids.includes(effective)) {
    effective = nextSelection(previous.current, ids, selected);
  }
  // biome-ignore lint/correctness/useExhaustiveDependencies: idsKey stands for ids
  useEffect(() => {
    previous.current = ids;
    if (pending.current && ids.includes(pending.current)) pending.current = null;
    if (effective !== selected) setSelected(effective);
  }, [idsKey, effective]);

  const scroller = useRef<HTMLDivElement>(null);
  useSelectedInSight(
    scroller,
    effective === null ? null : `accounts-row-${effective}`,
    effective === null ? -1 : ids.indexOf(effective),
  );

  return { groups, shown, ids, effective, scroller };
}
