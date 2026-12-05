import type { PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { DragHandle } from "../../ui/DragHandle";
import { MoreMark } from "../../ui/MoreMark";
import { StatusBadge } from "../../ui/StatusBadge";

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
      className={`group h-row ${selected ? "bg-accent-soft" : "hover:bg-surface-2"} ${dim ? "text-muted" : ""} ${dragged ? "opacity-40" : ""}`}
    >
      <td
        className={`border-b border-line pr-5 pl-2 ${selected ? "shadow-[inset_3px_0_0_var(--accent)]" : ""}`}
      >
        <span className="flex min-w-0 items-center gap-2">
          <DragHandle
            label={t("conventions.dragHandle")}
            selected={selected}
            onStart={onDragStart}
          />
          <span className="flex min-w-0 items-center">
            {/* ACV-570: a name too long for its column is cut, and shows whole on hover. */}
            <span className="truncate" title={account.name}>
              {account.name}
            </span>
            {account.account_state === "closed" && (
              <StatusBadge className="ml-2 shrink-0">{t("accounts.closed")}</StatusBadge>
            )}
            {account.left_out_of_totals && (
              <StatusBadge className="ml-2 shrink-0">{t("accounts.leftOut")}</StatusBadge>
            )}
          </span>
        </span>
      </td>
      <td className="border-b border-line px-5 text-muted">
        {t(`accounts.types.${account.account_type}`)}
      </td>
      {!narrow && (
        <>
          <td className="truncate border-b border-line px-5 text-muted" title={bank}>
            {bank}
          </td>
          <td className="truncate border-b border-line px-5 text-muted" title={holders}>
            {holders}
          </td>
        </>
      )}
      <td className="border-b border-line px-5 text-right">
        <Amount cents={account.bank_balance} kind="balance" />
      </td>
      <td className="border-b border-line px-5 text-right">
        <Amount cents={account.real_balance} kind="balance" />
      </td>
      <td className="border-b border-line pr-2 text-right">
        <MoreMark
          id={`accounts-row-${account.account_id}-more`}
          label={t("conventions.moreActions")}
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
