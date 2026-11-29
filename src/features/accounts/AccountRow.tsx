import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { StatusBadge } from "../../ui/StatusBadge";

/** One account of the list, its balances and markers (ACV). */
export function AccountRow({
  account,
  lists,
  selected,
  onSelect,
}: {
  account: AccountOverview;
  lists: AccountLists;
  selected: boolean;
  onSelect: () => void;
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
      onClick={onSelect}
      className={`h-row ${selected ? "bg-accent-soft" : ""} ${dim ? "text-muted" : ""}`}
    >
      <td
        className={`border-b border-line pr-5 pl-8 ${selected ? "shadow-[inset_3px_0_0_var(--accent)]" : ""}`}
      >
        {account.name}
        {account.account_state === "closed" && (
          <StatusBadge className="ml-2">{t("accounts.closed")}</StatusBadge>
        )}
        {account.left_out_of_totals && (
          <StatusBadge className="ml-2">{t("accounts.leftOut")}</StatusBadge>
        )}
      </td>
      <td className="border-b border-line px-5 text-muted">
        {t(`accounts.types.${account.account_type}`)}
      </td>
      <td className="border-b border-line px-5 text-muted">{bank}</td>
      <td className="border-b border-line px-5 text-muted">{holders}</td>
      <td className="border-b border-line px-5 text-right">
        <Amount cents={account.bank_balance} kind="balance" />
      </td>
      <td className="border-b border-line px-5 text-right">
        <Amount cents={account.real_balance} kind="balance" />
      </td>
    </tr>
  );
}
