import type { PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { DragHandle } from "../../ui/DragHandle";
import { dateFormatter } from "../../ui/dates";
import { MoreMark } from "../../ui/MoreMark";
import { StatusBadge } from "../../ui/StatusBadge";
import { valueNote } from "./presenter";

/** One account of the list, its balances and markers, and its mouse gestures (ACV, UXC-350);
 * narrow, without Bank and Holders (ACV-560). */
export function AccountRow({
  account,
  lists,
  narrow,
  selected,
  menuOpen,
  dragged,
  onSelect,
  onEdit,
  onMenu,
  onDragStart,
}: {
  account: AccountOverview;
  lists: AccountLists;
  narrow: boolean;
  selected: boolean;
  menuOpen: boolean;
  dragged: boolean;
  onSelect: () => void;
  onEdit: () => void;
  onMenu: (at: { x: number; y: number }) => void;
  onDragStart: (event: PointerEvent<HTMLElement>) => void;
}) {
  const { t, i18n } = useTranslation();
  const bank = lists.banks.find((b) => b.bank_id === account.bank_id)?.name ?? t("accounts.noBank");
  const holders = account.holder_ids
    .map((id) => lists.holders.find((h) => h.holder_id === id)?.name ?? "")
    .sort(new Intl.Collator(i18n.language).compare)
    .join(", ");
  const investment = account.account_type === "investment";
  const note = investment ? valueNote(account, dateFormatter(i18n.language)) : null;
  const noteText = note && t(note.key, note.values);
  const dim = account.account_state === "closed" || account.left_out_of_totals;
  return (
    <tr
      id={`accounts-row-${account.account_id}`}
      aria-selected={selected}
      data-drag-id={account.account_id}
      data-drag-group={account.account_group_id}
      onClick={onSelect}
      onDoubleClick={onEdit}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu({ x: event.clientX, y: event.clientY });
      }}
      // A row is round at its ends: its cells, not the row, carry its colour.
      className={`group h-row *:first:rounded-l-ui *:last:rounded-r-ui ${selected ? "*:bg-accent-soft" : "hover:*:bg-surface-2"} ${dim ? "text-muted" : ""} ${dragged ? "opacity-40" : ""}`}
    >
      <td className={`pr-4 ${dim ? "" : "font-medium"}`}>
        <span className="flex min-w-0 items-center">
          <DragHandle label={t("common.dragHandle")} selected={selected} onStart={onDragStart} />
          <span className="flex min-w-0 items-center">
            {/* ACV-570: a name too long for its column is cut, and shows whole on hover. */}
            <span className="truncate" title={account.name}>
              {account.name}
            </span>
            {noteText && (
              <span
                className="ml-2 min-w-16 truncate text-small font-normal text-muted"
                title={noteText}
              >
                {noteText}
              </span>
            )}
            {account.account_state === "closed" && (
              <StatusBadge className="ml-2 shrink-0">{t("accounts.closed")}</StatusBadge>
            )}
            {account.left_out_of_totals && (
              <StatusBadge className="ml-2 shrink-0">{t("accounts.leftOut")}</StatusBadge>
            )}
          </span>
        </span>
      </td>
      <td className="px-4 text-muted">{t(`accounts.types.${account.account_type}`)}</td>
      {!narrow && (
        <>
          <td className="truncate px-4 text-muted" title={bank}>
            {bank}
          </td>
          <td className="truncate px-4 text-muted" title={holders}>
            {holders}
          </td>
        </>
      )}
      <td className={`pr-4 text-right whitespace-nowrap ${investment ? "" : "pl-4"}`}>
        {investment && <span className="mr-1.5 text-small text-muted">{t("accounts.paidIn")}</span>}
        <Amount amount={account.bank_balance} kind="balance" />
      </td>
      <td className="px-4 text-right">
        <Amount amount={account.real_balance} kind="balance" />
      </td>
      <td className="pr-1.5 text-right">
        <MoreMark
          id={`accounts-row-${account.account_id}-more`}
          label={t("common.moreActions")}
          selected={selected}
          open={menuOpen}
          onOpen={(event) => {
            onSelect();
            const rect = event.currentTarget.getBoundingClientRect();
            onMenu({ x: rect.right - 240, y: rect.bottom + 4 });
          }}
        />
      </td>
    </tr>
  );
}
