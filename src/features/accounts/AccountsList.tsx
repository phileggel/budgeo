import { Plus } from "lucide-react";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountId, AccountLists, AccountOverview, AccountsOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Band } from "../../ui/Band";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { KeyTip } from "../../ui/KeyTip";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { useElementSize } from "../../ui/useElementSize";
import { AccountDialog } from "./AccountDialog";
import { AccountsListTable } from "./AccountsListTable";
import { CloseDialog } from "./CloseDialog";
import { ListsDialog } from "./ListsDialog";
import { isClosed } from "./presenter";
import { type Open, useAccountsListActions } from "./useAccountsListActions";
import { useAccountsListKeys } from "./useAccountsListKeys";
import { useAccountsListSelection } from "./useAccountsListSelection";
import { ValueDialog } from "./ValueDialog";

/** ACV-560: under this width, in pixels, the view is narrow. */
const NARROW = 1_050;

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

  const { groups, shown, ids, effective, scroller } = useAccountsListSelection({
    overview,
    showClosed,
    selected,
    setSelected,
    pending,
  });

  const current = shown.find((account) => account.account_id === effective) ?? null;
  const allAccounts = overview.account_groups.flatMap((group) => group.accounts);
  const keyName = {
    ctrl: t("common.keyCtrl"),
    alt: t("common.keyAlt"),
    enter: t("common.keyEnter"),
  };

  const { writes, change, startNew, neighbour, move, closeOrReopen, drag, start, closeMenu } =
    useAccountsListActions({ lists, shown, table, setMessage, setOpen, setSelected });
  useAccountsListKeys({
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
  });

  function menuFor(account: AccountOverview): MenuEntry[] {
    return [
      {
        id: "transactions",
        label: t("accounts.menuTransactions"),
        keys: [keyName.enter],
        choose: () => onOpen(account.account_id),
      },
      // ACV-670: only an investment has a value.
      ...(account.account_type === "investment"
        ? [
            {
              id: "value",
              label: t("accounts.menuValue"),
              keys: [keyName.ctrl, "U"],
              choose: () => setOpen({ kind: "value", account }),
            },
          ]
        : []),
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
        <Plus aria-hidden size={16} />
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

  return (
    <section ref={view} className="flex min-h-0 flex-1 flex-col">
      <Band
        title={t("accounts.title")}
        balances={
          allAccounts.length > 0
            ? [
                {
                  label: t("accounts.bankTotal"),
                  amount: <Amount amount={overview.overall_total.bank_balance} kind="balance" />,
                },
                {
                  label: t("accounts.realTotal"),
                  amount: <Amount amount={overview.overall_total.real_balance} kind="balance" />,
                  main: true,
                },
              ]
            : []
        }
      />

      {allAccounts.length === 0 ? (
        <div className="grid flex-1 place-items-center text-center">
          <div>
            <p className="mb-1.5 text-subheading font-semibold">{t("accounts.emptyTitle")}</p>
            <p className="mb-3.5 text-muted">{t("accounts.emptyText")}</p>
            <div className="flex justify-center gap-2">
              {newButton}
              {listsButton}
            </div>
          </div>
        </div>
      ) : (
        <>
          <div className="flex items-center gap-2 px-4 pt-3 pb-2">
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
            <AccountsListTable
              groups={groups}
              lists={lists}
              narrow={narrow}
              columns={columns}
              effective={effective}
              open={open}
              drag={drag}
              table={table}
              setSelected={setSelected}
              setOpen={setOpen}
              start={start}
            />
          </div>
        </>
      )}

      {message && (
        <p role="alert" className="mx-4 my-2 text-negative">
          {message}
        </p>
      )}

      {drag && dragged && (
        <div
          id="accounts-dragged"
          aria-hidden
          style={{ left: drag.x + 12, top: drag.y + 8 }}
          className="raised pointer-events-none fixed z-30 flex h-row items-center gap-2 rounded-ui border-2 border-accent bg-raised px-3 shadow-xl"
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
      {open?.kind === "value" && (
        <ValueDialog account={open.account} onClose={() => setOpen(null)} />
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
