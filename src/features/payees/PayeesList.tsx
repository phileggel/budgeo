import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { CategoryNode, PayeeId, PayeeSummary } from "../../bindings";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { KeyTip } from "../../ui/KeyTip";
import { nextSelection } from "../../ui/lists";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { SHELL_KEYS_ACT, type Shortcut, useShortcuts } from "../../ui/shortcuts";
import { holds, joinedPath } from "../../ui/text";
import { useSelectedInSight } from "../../ui/useSelectedInSight";
import { MergeDialog } from "./MergeDialog";
import { PayeeDialog } from "./PayeeDialog";
import { PayeeRow } from "./PayeeRow";
import { shownPayees } from "./presenter";
import { usePayeeKeys } from "./usePayeeKeys";
import { usePayeeWrites } from "./usePayees";

type Open =
  | { kind: "new" }
  | { kind: "change"; payee: PayeeSummary }
  | { kind: "merge"; payee: PayeeSummary }
  | { kind: "menu"; payee: PayeeSummary; at: { x: number; y: number } }
  | null;

/** The payees, their search, keys, menu and dialogs (PYV). */
export function PayeesList({ payees, nodes }: { payees: PayeeSummary[]; nodes: CategoryNode[] }) {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  const writes = usePayeeWrites();
  // PYV-160: the search is empty each time the view is opened.
  const [text, setText] = useState("");
  const [selected, setSelected] = useState<PayeeId | null>(null);
  const [open, setOpen] = useState<Open>(null);
  const [message, setMessage] = useState<string | null>(null);
  const pending = useRef<PayeeId | null>(null);
  const searchField = useRef<HTMLInputElement>(null);

  const shown = useMemo(() => shownPayees(payees, text, language), [payees, text, language]);
  const ids = shown.map((payee) => payee.payee_id);
  const previous = useRef<string[]>([]);
  const idsKey = ids.join(",");
  const incomeLabel = t("payees.kindIncome");
  const expenseLabel = t("payees.kindExpense");
  const categories = useMemo(
    () =>
      nodes.map((node) => ({
        id: node.category_id,
        label: joinedPath([node.kind === "income" ? incomeLabel : expenseLabel, ...node.path]),
      })),
    [nodes, incomeLabel, expenseLabel],
  );
  const paths = useMemo(() => new Map(categories.map((c) => [c.id, c.label])), [categories]);

  // UXC-090, UXC-100: the selection follows the list as it changes; a payee created, changed
  // or kept is selected once the list shows it (PYV-280).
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
    effective === null ? null : `payees-row-${effective}`,
    effective === null ? -1 : ids.indexOf(effective),
  );

  const current = shown.find((payee) => payee.payee_id === effective) ?? null;
  const some = payees.length > 0;
  const key = {
    ctrl: t("common.keyCtrl"),
    delete: t("common.keyDelete"),
    escape: t("common.keyEscape"),
  };

  /** PYV-280: the payee saved or kept is shown selected, the search emptied if it hides it. */
  const follow = useCallback(
    (id: PayeeId, name: string) => {
      pending.current = id;
      setSelected(id);
      if (!holds(name.trim(), text)) setText("");
      setOpen(null);
    },
    [text],
  );

  const startNew = useCallback(() => setOpen({ kind: "new" }), []);
  const startChange = useCallback((payee: PayeeSummary) => setOpen({ kind: "change", payee }), []);
  // PYV-240: with a single payee, merging does nothing.
  const startMerge = useCallback(
    (payee: PayeeSummary) => {
      if (payees.length > 1) setOpen({ kind: "merge", payee });
    },
    [payees.length],
  );
  const remove = useCallback(
    async (payee: PayeeSummary) => {
      const failure = await writes.remove(payee.payee_id, payee.name);
      if (failure) setMessage(t(failure.key, failure.values ?? {}));
    },
    [writes, t],
  );
  const closeMenu = useCallback(() => setOpen((was) => (was?.kind === "menu" ? null : was)), []);

  usePayeeKeys({
    open,
    current,
    ids,
    searchField,
    setMessage,
    setSelected,
    setText,
    startNew,
    startChange,
    startMerge,
    remove,
  });

  // KSV-030: the keys that act in the view, in the order of its spec.
  const viewKeys: Shortcut[] = [{ keys: [key.ctrl, "N"], label: t("payees.newPayee") }];
  if (some) {
    viewKeys.push({ keys: ["F2"], label: t("payees.menuChange") });
    if (payees.length > 1) viewKeys.push({ keys: [key.ctrl, "M"], label: t("payees.menuMerge") });
    viewKeys.push({ keys: [key.delete], label: t("payees.menuDelete") });
  }
  viewKeys.push({ keys: [key.ctrl, "F"], label: t("payees.search") });
  if (some) viewKeys.push({ keys: [key.escape], label: t("payees.shortcutClearSearch") });
  useShortcuts({
    title: t("payees.title"),
    keys: viewKeys,
    shared: some ? [{ keys: ["↑", "↓"], label: t("payees.shortcutSelect") }] : [],
  });

  function menuFor(payee: PayeeSummary): MenuEntry[] {
    return [
      {
        id: "change",
        label: t("payees.menuChange"),
        keys: ["F2"],
        choose: () => startChange(payee),
      },
      {
        id: "merge",
        label: t("payees.menuMerge"),
        keys: [key.ctrl, "M"],
        // PYV-240, UXC-390: shown, and cannot be chosen, with a single payee.
        disabled: payees.length < 2,
        choose: () => startMerge(payee),
      },
      "separator",
      {
        id: "delete",
        label: t("payees.menuDelete"),
        keys: [key.delete],
        danger: true,
        choose: () => void remove(payee),
      },
    ];
  }

  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-end justify-between border-b border-line px-5 pt-4 pb-3">
        <h1 className="text-xl font-semibold">{t("payees.title")}</h1>
        {/* PYV-250: how many there are, or how many the search shows. */}
        {some && (
          <span id="payees-count" className="text-xs text-muted">
            {t("payees.count", { count: shown.length })}
          </span>
        )}
      </header>
      <div className="flex items-center gap-2 border-b border-line px-5 py-2">
        <KeyTip label={t("payees.newPayee")} keys={[key.ctrl, "N"]}>
          <Button id="payees-new" variant="primary" onClick={startNew}>
            {t("payees.newPayee")}
          </Button>
        </KeyTip>
        <KeyTip label={t("payees.search")} keys={[key.ctrl, "F"]} className="ml-auto">
          <Input
            ref={searchField}
            id="payees-search"
            type="search"
            aria-label={t("payees.search")}
            placeholder={t("payees.search")}
            autoComplete="off"
            spellCheck={false}
            {...SHELL_KEYS_ACT}
            value={text}
            onChange={(event) => setText(event.target.value)}
            className="h-row w-[260px] rounded-ui border border-line-strong bg-surface px-2 text-text outline-hidden placeholder:text-muted focus:border-accent focus:outline-2 focus:outline-solid focus:outline-accent-soft"
          />
        </KeyTip>
      </div>

      {!some ? (
        <div className="grid flex-1 place-items-center text-center">
          <p className="text-muted">{t("payees.empty")}</p>
        </div>
      ) : (
        <div ref={scroller} id="payees-list-scroller" className="min-h-0 flex-1 overflow-auto">
          <table className="w-full border-collapse select-none">
            <thead>
              <tr className="text-left text-small font-semibold tracking-wider text-muted uppercase">
                <th className="border-b border-line-strong px-5 py-1.5">
                  {t("payees.columnPayee")}
                </th>
                <th className="w-[300px] border-b border-line-strong px-5">
                  {t("payees.columnCategory")}
                </th>
                <th className="w-[220px] border-b border-line-strong px-5">
                  {t("payees.columnNote")}
                </th>
                <th className="w-10 border-b border-line-strong" />
              </tr>
            </thead>
            <tbody>
              {shown.map((payee) => {
                const on = payee.payee_id === effective;
                const path = payee.default_category_id
                  ? paths.get(payee.default_category_id)
                  : undefined;
                return (
                  <PayeeRow
                    key={payee.payee_id}
                    payee={payee}
                    on={on}
                    path={path}
                    menuOpen={open?.kind === "menu" && open.payee.payee_id === payee.payee_id}
                    setSelected={setSelected}
                    setMessage={setMessage}
                    setOpen={setOpen}
                    startChange={startChange}
                  />
                );
              })}
            </tbody>
          </table>
          {shown.length === 0 && (
            <p className="px-5 py-8 text-center text-muted">{t("payees.noMatch", { text })}</p>
          )}
        </div>
      )}

      {message && (
        <p role="alert" className="mx-5 my-2 text-negative">
          {message}
        </p>
      )}

      {open?.kind === "menu" && (
        <Menu
          id="payees-menu"
          label={open.payee.name}
          entries={menuFor(open.payee)}
          at={open.at}
          onClose={closeMenu}
        />
      )}
      {(open?.kind === "new" || open?.kind === "change") && (
        <PayeeDialog
          payee={open.kind === "change" ? open.payee : undefined}
          categories={categories}
          onCancel={() => setOpen(null)}
          onDone={follow}
        />
      )}
      {open?.kind === "merge" && (
        <MergeDialog
          payee={open.payee}
          payees={payees}
          onCancel={() => setOpen(null)}
          onMerged={(kept) => follow(kept.payee_id, kept.name)}
        />
      )}
    </section>
  );
}
