import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccountLists, AccountOverview, AccountsOverview } from "../../bindings";
import { Amount } from "../../ui/Amount";
import { Button } from "../../ui/Button";
import { Kbd } from "../../ui/Kbd";
import { StatusBadge } from "../../ui/StatusBadge";
import { AccountDialog } from "./AccountDialog";
import { CloseDialog } from "./CloseDialog";
import { ListsDialog } from "./ListsDialog";
import { nextSelection, shownAccounts, shownGroups } from "./presenter";
import { useAccountActions, useAccounts } from "./useAccounts";

type Open =
  | { kind: "new" }
  | { kind: "edit"; account: AccountOverview }
  | { kind: "close"; account: AccountOverview }
  | { kind: "lists" }
  | null;

/** The view `accounts` (ACV): its states, its keys and its dialogs. */
export function AccountsView() {
  const { t } = useTranslation();
  const { state, reload } = useAccounts();
  const [retrying, setRetrying] = useState(false);
  const retry = async () => {
    setRetrying(true);
    await reload();
    setRetrying(false);
  };

  if (state.status === "loading" || retrying) {
    return (
      <Centered>
        <p className="text-muted">{t("conventions.loading")}</p>
      </Centered>
    );
  }
  if (state.status === "failed") {
    return (
      <Centered>
        <p className="mb-3 font-semibold">{t("conventions.loadFailed")}</p>
        <Button id="accounts-retry" variant="primary" onClick={() => void retry()}>
          {t("conventions.tryAgain")}
        </Button>
      </Centered>
    );
  }
  return (
    <>
      {state.stale && (
        <p
          role="alert"
          className="flex items-center gap-3 border-b border-line px-5 py-2 text-negative"
        >
          {t("conventions.loadFailed")}
          <Button id="accounts-retry-stale" onClick={() => void reload()}>
            {t("conventions.tryAgain")}
          </Button>
        </p>
      )}
      <AccountsList overview={state.overview} lists={state.lists} reload={reload} />
    </>
  );
}

function Centered({ children }: { children: React.ReactNode }) {
  const { t } = useTranslation();
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <header className="border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("accounts.title")}</h1>
      </header>
      <div className="grid flex-1 place-items-center text-center">
        <div>{children}</div>
      </div>
    </section>
  );
}

function AccountsList({
  overview,
  lists,
  reload,
}: {
  overview: AccountsOverview;
  lists: AccountLists;
  reload: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const actions = useAccountActions();
  // ACV-210: closed accounts are hidden each time the view is shown.
  const [showClosed, setShowClosed] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [open, setOpen] = useState<Open>(null);
  const [message, setMessage] = useState<string | null>(null);
  const pending = useRef<string | null>(null);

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

  const current = shown.find((account) => account.account_id === effective) ?? null;
  const allAccounts = overview.account_groups.flatMap((group) => group.accounts);

  const change = useCallback(
    async (run: () => Promise<unknown>) => {
      try {
        await run();
        await reload();
      } catch {
        setMessage(t("conventions.changeFailed"));
      }
    },
    [reload, t],
  );

  const startNew = useCallback(() => {
    if (lists.account_groups.length === 0) setMessage(t("accounts.noGroup"));
    else if (lists.holders.length === 0) setMessage(t("accounts.noHolder"));
    else setOpen({ kind: "new" });
  }, [lists, t]);

  useEffect(() => {
    if (open) return;
    function onKey(event: KeyboardEvent) {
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
        if (!current) return;
        // ACV-120, UXC-120: before or after the account shown next to it in its group.
        const mates = shown.filter((a) => a.account_group_id === current.account_group_id);
        const index = mates.indexOf(current);
        const other = mates[key === "arrowup" ? index - 1 : index + 1];
        if (other) void change(() => actions.reorderAccount(current.account_id, other.position));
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
        if (!current) return;
        if (current.account_state === "open") setOpen({ kind: "close", account: current });
        else void change(() => actions.reopenAccount(current.account_id));
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, current, shown, ids, change, startNew, actions]);

  const groupId = current?.account_group_id ?? lists.account_groups[0]?.account_group_id ?? "";

  return (
    <section className="flex min-h-0 flex-1 flex-col">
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
              <Button id="accounts-new" variant="primary" onClick={startNew}>
                {t("accounts.newAccount")}
              </Button>
              <Button id="accounts-lists" onClick={() => setOpen({ kind: "lists" })}>
                {t("accounts.lists")}
              </Button>
            </div>
          </div>
        </div>
      ) : (
        <>
          <div className="flex items-center gap-2 border-b border-line px-5 py-2">
            <Button id="accounts-new" variant="primary" onClick={startNew}>
              {t("accounts.newAccount")}
            </Button>
            <Button id="accounts-lists" onClick={() => setOpen({ kind: "lists" })}>
              {t("accounts.lists")}
            </Button>
            <label className="ml-auto flex items-center gap-1.5 text-muted">
              <input
                id="accounts-show-closed"
                type="checkbox"
                checked={showClosed}
                onChange={(e) => setShowClosed(e.target.checked)}
              />
              {t("accounts.showClosed")}
            </label>
          </div>
          <table className="w-full border-collapse">
            <thead>
              <tr className="text-left text-small font-semibold tracking-wider text-muted uppercase">
                <th className="border-b border-line-strong px-5 py-1.5">
                  {t("accounts.columnAccount")}
                </th>
                <th className="w-[170px] border-b border-line-strong px-5">
                  {t("accounts.columnType")}
                </th>
                <th className="w-[150px] border-b border-line-strong px-5">
                  {t("accounts.columnBank")}
                </th>
                <th className="w-[130px] border-b border-line-strong px-5">
                  {t("accounts.columnHolders")}
                </th>
                <th className="w-[150px] border-b border-line-strong px-5 text-right">
                  {t("accounts.columnBankBalance")}
                </th>
                <th className="w-[150px] border-b border-line-strong px-5 text-right">
                  {t("accounts.columnRealBalance")}
                </th>
              </tr>
            </thead>
            <tbody>
              {groups.map((group) => (
                <Fragment key={group.account_group_id}>
                  <tr className="bg-bg text-small font-semibold tracking-wider text-muted uppercase">
                    <td colSpan={4} className="h-row border-b border-line px-5">
                      {group.name}
                    </td>
                    <td className="border-b border-line px-5 text-right normal-case">
                      <Amount cents={group.account_group_total.bank_balance} kind="balance" />
                    </td>
                    <td className="border-b border-line px-5 text-right normal-case">
                      <Amount cents={group.account_group_total.real_balance} kind="balance" />
                    </td>
                  </tr>
                  {group.accounts.map((account) => (
                    <AccountRow
                      key={account.account_id}
                      account={account}
                      lists={lists}
                      selected={account.account_id === effective}
                      onSelect={() => setSelected(account.account_id)}
                    />
                  ))}
                </Fragment>
              ))}
            </tbody>
          </table>
        </>
      )}

      {message && (
        <p role="alert" className="mx-5 my-2 text-negative">
          {message}
        </p>
      )}

      <footer className="mt-auto flex flex-wrap gap-4 border-t border-line px-5 py-2 text-xs text-muted">
        <span>
          <Kbd>↑</Kbd> <Kbd>↓</Kbd> {t("accounts.keyAccount")}
        </span>
        <span>
          <Kbd>{t("conventions.keyCtrl")}</Kbd> <Kbd>N</Kbd> {t("accounts.keyNew")}
        </span>
        <span>
          <Kbd>F2</Kbd> {t("accounts.keyEdit")}
        </span>
        <span>
          <Kbd>{t("conventions.keyCtrl")}</Kbd> <Kbd>W</Kbd> {t("accounts.keyClose")}
        </span>
        <span>
          <Kbd>{t("conventions.keyAlt")}</Kbd> <Kbd>↑</Kbd> <Kbd>↓</Kbd> {t("accounts.keyMove")}
        </span>
        <span>
          <Kbd>{t("conventions.keyCtrl")}</Kbd> <Kbd>H</Kbd> {t("accounts.keyClosed")}
        </span>
        <span>
          <Kbd>{t("conventions.keyCtrl")}</Kbd> <Kbd>L</Kbd> {t("accounts.keyLists")}
        </span>
      </footer>

      {(open?.kind === "new" || open?.kind === "edit") && (
        <AccountDialog
          account={open.kind === "edit" ? open.account : undefined}
          lists={lists}
          groupId={groupId}
          onCancel={() => setOpen(null)}
          onDone={(created) => {
            if (created) pending.current = created;
            setOpen(null);
            void reload();
          }}
        />
      )}
      {open?.kind === "close" && (
        <CloseDialog
          account={open.account}
          onCancel={() => setOpen(null)}
          onClose={() => {
            setOpen(null);
            void change(() => actions.closeAccount(open.account.account_id));
          }}
        />
      )}
      {open?.kind === "lists" && (
        <ListsDialog lists={lists} onChanged={reload} onDone={() => setOpen(null)} />
      )}
    </section>
  );
}

function AccountRow({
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
