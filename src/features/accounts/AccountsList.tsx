import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId, AccountLists, AccountOverview, AccountsOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { useDialogOpen } from "../../ui/Dialog";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { useShortcuts } from "../../ui/shortcuts";
import { droppedPosition, useDragReorder } from "../../ui/useDragReorder";
import { nextSelection } from "../shared/lists";
import { useElementSize } from "../shared/useElementSize";
import { useSelectedInSight } from "../shared/useSelectedInSight";
import { AccountDialog } from "./AccountDialog";
import { AccountRow } from "./AccountRow";
import { CloseDialog } from "./CloseDialog";
import { ListsDialog } from "./ListsDialog";
import { isClosed, shownAccounts, shownGroups } from "./presenter";
import { useAccountWrites } from "./useAccounts";

/** ACV-560: under this width, in pixels, the view is narrow. */
const NARROW = 1_050;

/** The controls Enter acts on by itself. */
const CONTROLS = "button, a, input, select, textarea";

type Open =
  | { kind: "new" }
  | { kind: "edit"; account: AccountOverview }
  | { kind: "close"; account: AccountOverview }
  | { kind: "lists" }
  | { kind: "menu"; account: AccountOverview; at: { x: number; y: number } }
  | null;

/** The accounts by account group, with their totals, keys, gestures and dialogs (ACV). */
export function AccountsList({
  overview,
  lists,
  onOpen,
  cameFrom,
}: {
  overview: AccountsOverview;
  lists: AccountLists;
  onOpen: (accountId: AccountId) => void;
  cameFrom?: AccountId;
}) {
  const { t } = useTranslation();
  const writes = useAccountWrites();
  const dialogOpen = useDialogOpen();
  // ACV-210: closed accounts are hidden each time the view is shown; ACV-520: back from a
  // closed account's transactions, they are shown, and the account is selected.
  const [showClosed, setShowClosed] = useState(
    () => cameFrom !== undefined && isClosed(overview, cameFrom),
  );
  const [selected, setSelected] = useState<string | null>(cameFrom ?? null);
  const [open, setOpen] = useState<Open>(null);
  const [message, setMessage] = useState<string | null>(null);
  const pending = useRef<string | null>(null);
  const table = useRef<HTMLTableSectionElement>(null);
  const view = useRef<HTMLElement>(null);
  // ACV-560: a narrow view draws the list as list-narrow, Bank and Holders hidden. A view
  // not yet measured (width 0) is not narrow.
  const { width } = useElementSize(view);
  const narrow = width > 0 && width < NARROW;
  /** The table's columns: Bank and Holders are the two a narrow view hides. */
  const columns = narrow ? 5 : 7;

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

  const current = shown.find((account) => account.account_id === effective) ?? null;
  const allAccounts = overview.account_groups.flatMap((group) => group.accounts);
  const keyName = {
    ctrl: t("conventions.keyCtrl"),
    alt: t("conventions.keyAlt"),
    enter: t("conventions.keyEnter"),
  };

  // The core's changes bring the view up to date (ADR-002); a change not made says so.
  const change = useCallback(
    async (run: () => Promise<{ key: string } | null>) => {
      const failure = await run();
      if (failure) setMessage(t(failure.key));
    },
    [t],
  );

  const startNew = useCallback(() => {
    if (lists.account_groups.length === 0) setMessage(t("accounts.noGroup"));
    else setOpen({ kind: "new" });
  }, [lists, t]);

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
    [change, writes],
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
    [shown, change, writes],
  );
  const { drag, start } = useDragReorder(table, drop);
  const closeMenu = useCallback(() => setOpen((was) => (was?.kind === "menu" ? null : was)), []);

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
  }, [open, dialogOpen, drag, current, ids, startNew, move, closeOrReopen, onOpen]);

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
    ],
    shared: some ? [{ keys: ["↑", "↓"], label: t("accounts.shortcutSelect") }] : [],
  });

  function menuFor(account: AccountOverview): MenuEntry[] {
    return [
      {
        id: "transactions",
        label: t("accounts.menuTransactions"),
        keys: [keyName.enter],
        choose: () => onOpen(account.account_id),
      },
      "separator",
      {
        id: "change",
        label: t("accounts.menuChange"),
        keys: ["F2"],
        choose: () => setOpen({ kind: "edit", account }),
      },
      "separator",
      {
        id: "up",
        label: t("accounts.menuMoveUp"),
        keys: [keyName.alt, "↑"],
        disabled: !neighbour(account, -1),
        choose: () => move(account, -1),
      },
      {
        id: "down",
        label: t("accounts.menuMoveDown"),
        keys: [keyName.alt, "↓"],
        disabled: !neighbour(account, 1),
        choose: () => move(account, 1),
      },
      "separator",
      {
        id: "close",
        label: t(account.account_state === "open" ? "accounts.menuClose" : "accounts.menuReopen"),
        keys: [keyName.ctrl, "W"],
        choose: () => closeOrReopen(account),
      },
    ];
  }

  const groupId = current?.account_group_id ?? lists.account_groups[0]?.account_group_id ?? "";
  const dragged = drag ? shown.find((a) => a.account_id === drag.id) : undefined;

  const newButton = (
    <KeyTip label={t("accounts.newAccount")} keys={[keyName.ctrl, "N"]}>
      <Button id="accounts-new" variant="primary" onClick={startNew}>
        {t("accounts.newAccount")}
      </Button>
    </KeyTip>
  );
  const listsButton = (
    <KeyTip label={t("accounts.lists")} keys={[keyName.ctrl, "L"]}>
      <Button id="accounts-lists" onClick={() => setOpen({ kind: "lists" })}>
        {t("accounts.lists")}
      </Button>
    </KeyTip>
  );

  /** The drop line, between two rows of the dragged account's group (UXC-460). */
  const line = (
    <tr aria-hidden id="accounts-drop-line">
      <td colSpan={columns} className="relative h-0 p-0">
        <div className="absolute -top-px right-0 left-2 h-0.5 bg-accent" />
      </td>
    </tr>
  );

  return (
    <section ref={view} className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-end justify-between border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("accounts.title")}</h1>
        {allAccounts.length > 0 && (
          <div className="flex gap-7 text-right">
            <div>
              <div className="text-small text-muted">{t("accounts.bankTotal")}</div>
              <div className="text-[17px] font-semibold">
                <Amount cents={overview.overall_total.bank_balance} kind="balance" />
              </div>
            </div>
            <div>
              <div className="text-small text-muted">{t("accounts.realTotal")}</div>
              <div className="text-[17px] font-semibold">
                <Amount cents={overview.overall_total.real_balance} kind="balance" />
              </div>
            </div>
          </div>
        )}
      </header>

      {allAccounts.length === 0 ? (
        <div className="grid flex-1 place-items-center text-center">
          <div>
            <p className="mb-1.5 text-base font-semibold">{t("accounts.emptyTitle")}</p>
            <p className="mb-3.5 text-muted">{t("accounts.emptyText")}</p>
            <div className="flex justify-center gap-2">
              {newButton}
              {listsButton}
            </div>
          </div>
        </div>
      ) : (
        <>
          <div className="flex items-center gap-2 border-b border-line px-5 py-2">
            {newButton}
            {listsButton}
            <KeyTip label={t("accounts.showClosed")} keys={[keyName.ctrl, "H"]} className="ml-auto">
              <Checkbox
                id="accounts-show-closed"
                className="text-muted"
                label={t("accounts.showClosed")}
                checked={showClosed}
                onChange={(e) => setShowClosed(e.target.checked)}
              />
            </KeyTip>
          </div>
          {/* #115: the list scrolls inside the view, under its header and its buttons. */}
          <div
            ref={scroller}
            id="accounts-list-scroller"
            className="min-h-0 flex-1 overflow-y-auto"
          >
            <table className="w-full table-fixed border-collapse select-none">
              <thead>
                <tr className="text-left text-small font-semibold tracking-wider text-muted uppercase">
                  <th className="border-b border-line-strong px-5 py-1.5">
                    {t("accounts.columnAccount")}
                  </th>
                  <th
                    className={`${narrow ? "w-[120px]" : "w-[170px]"} border-b border-line-strong px-5`}
                  >
                    {t("accounts.columnType")}
                  </th>
                  {!narrow && (
                    <>
                      <th className="w-[150px] border-b border-line-strong px-5">
                        {t("accounts.columnBank")}
                      </th>
                      <th className="w-[130px] border-b border-line-strong px-5">
                        {t("accounts.columnHolders")}
                      </th>
                    </>
                  )}
                  <th className="w-[150px] border-b border-line-strong px-5 text-right">
                    {t("accounts.columnBankBalance")}
                  </th>
                  <th className="w-[150px] border-b border-line-strong px-5 text-right">
                    {t("accounts.columnRealBalance")}
                  </th>
                  <th className="w-10 border-b border-line-strong" />
                </tr>
              </thead>
              <tbody ref={table}>
                {groups.map((group) => {
                  const here = drag?.inside && drag.group === group.account_group_id;
                  return (
                    <Fragment key={group.account_group_id}>
                      <tr className="bg-bg text-small font-semibold tracking-wider text-muted uppercase">
                        <td colSpan={columns - 3} className="h-row border-b border-line px-5">
                          {group.name}
                        </td>
                        <td className="border-b border-line px-5 text-right normal-case">
                          <Amount cents={group.account_group_total.bank_balance} kind="balance" />
                        </td>
                        <td className="border-b border-line px-5 text-right normal-case">
                          <Amount cents={group.account_group_total.real_balance} kind="balance" />
                        </td>
                        <td className="border-b border-line" />
                      </tr>
                      {here && drag.above === null && line}
                      {group.accounts.map((account) => (
                        <Fragment key={account.account_id}>
                          <AccountRow
                            account={account}
                            lists={lists}
                            narrow={narrow}
                            selected={account.account_id === effective}
                            menuOpen={
                              open?.kind === "menu" &&
                              open.account.account_id === account.account_id
                            }
                            dragged={drag?.id === account.account_id}
                            onSelect={() => setSelected(account.account_id)}
                            onEdit={() => setOpen({ kind: "edit", account })}
                            onMenu={(at) => {
                              setSelected(account.account_id);
                              setOpen({ kind: "menu", account, at });
                            }}
                            onDragStart={(event) => {
                              setSelected(account.account_id);
                              start(account.account_id, account.account_group_id, event);
                            }}
                          />
                          {here && drag.above === account.account_id && line}
                        </Fragment>
                      ))}
                    </Fragment>
                  );
                })}
              </tbody>
            </table>
          </div>
        </>
      )}

      {message && (
        <p role="alert" className="mx-5 my-2 text-negative">
          {message}
        </p>
      )}

      {drag && dragged && (
        <div
          id="accounts-dragged"
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="pointer-events-none fixed z-30 flex h-row items-center gap-2 rounded-ui border border-accent bg-surface px-3 shadow-xl"
        >
          <span className="text-muted">⠿</span> {dragged.name}
        </div>
      )}

      {open?.kind === "menu" && (
        <Menu
          id="accounts-menu"
          label={open.account.name}
          entries={menuFor(open.account)}
          at={open.at}
          onClose={closeMenu}
        />
      )}
      {(open?.kind === "new" || open?.kind === "edit") && (
        <AccountDialog
          account={open.kind === "edit" ? open.account : undefined}
          lists={lists}
          groupId={groupId}
          onCancel={() => setOpen(null)}
          onDone={(created) => {
            if (created) pending.current = created;
            setOpen(null);
          }}
        />
      )}
      {open?.kind === "close" && (
        <CloseDialog
          account={open.account}
          onCancel={() => setOpen(null)}
          onClose={() => {
            setOpen(null);
            void change(() => writes.closeAccount(open.account.account_id));
          }}
        />
      )}
      {open?.kind === "lists" && <ListsDialog lists={lists} onDone={() => setOpen(null)} />}
    </section>
  );
}
