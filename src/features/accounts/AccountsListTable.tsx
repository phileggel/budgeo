import { Fragment, type PointerEvent, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import type { AccountGroupOverview, AccountLists } from "../../bindings";
import { Amount } from "../../ui/Amount";
import type { Drag } from "../../ui/useDragReorder";
import { AccountRow } from "./AccountRow";
import type { Open } from "./useAccountsListActions";

/** The accounts' table, by account group, with the drop line of a drag (ACV, UXC-460). */
export function AccountsListTable({
  groups,
  lists,
  narrow,
  columns,
  effective,
  open,
  drag,
  table,
  setSelected,
  setOpen,
  start,
}: {
  groups: AccountGroupOverview[];
  lists: AccountLists;
  narrow: boolean;
  columns: number;
  effective: string | null;
  open: Open;
  drag: Drag | null;
  table: RefObject<HTMLTableSectionElement | null>;
  setSelected: (id: string | null) => void;
  setOpen: (open: Open) => void;
  start: (id: string, group: string, event: PointerEvent<HTMLElement>) => void;
}) {
  const { t } = useTranslation();

  /** The drop line, between two rows of the dragged account's group (UXC-460). */
  const line = (
    <tr aria-hidden id="accounts-drop-line">
      <td colSpan={columns} className="relative h-0 p-0">
        <div className="absolute -top-px right-2 left-2 h-0.5 rounded-full bg-accent" />
      </td>
    </tr>
  );

  return (
    <table className="w-full table-fixed border-separate border-spacing-0 select-none">
      <thead>
        <tr className="h-row text-left text-small font-normal text-muted">
          <th className="border-b border-line px-4 font-normal">{t("accounts.columnAccount")}</th>
          <th className="w-40 border-b border-line px-4 font-normal">{t("accounts.columnType")}</th>
          {!narrow && (
            <>
              <th className="w-40 border-b border-line px-4 font-normal">
                {t("accounts.columnBank")}
              </th>
              <th className="w-[120px] border-b border-line px-4 font-normal">
                {t("accounts.columnHolders")}
              </th>
            </>
          )}
          <th className="w-[150px] border-b border-line px-4 text-right font-normal">
            {t("accounts.columnBankBalance")}
          </th>
          <th className="w-[150px] border-b border-line px-4 text-right font-normal">
            {t("accounts.columnRealBalance")}
          </th>
          <th className="w-9 border-b border-line" />
        </tr>
      </thead>
      <tbody ref={table}>
        {groups.map((group) => {
          const here = drag?.inside && drag.group === group.account_group_id;
          return (
            <Fragment key={group.account_group_id}>
              <tr className="h-11 font-semibold">
                <td colSpan={columns - 3} className="px-4 pt-3">
                  {group.name}
                </td>
                <td className="px-4 pt-3 text-right">
                  <Amount amount={group.account_group_total.bank_balance} kind="balance" />
                </td>
                <td className="px-4 pt-3 text-right">
                  <Amount amount={group.account_group_total.real_balance} kind="balance" />
                </td>
                <td />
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
                      open?.kind === "menu" && open.account.account_id === account.account_id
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
  );
}
