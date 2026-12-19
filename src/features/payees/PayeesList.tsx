import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { CategoryNode, PayeeId, PayeeSummary } from "../../bindings";
import { nextSelection } from "../../ui/lists";
import { Menu, type MenuEntry } from "../../ui/Menu";
import { type Shortcut, useShortcuts } from "../../ui/shortcuts";
import { holds, joinedPath } from "../../ui/text";
import { useSelectedInSight } from "../../ui/useSelectedInSight";
import { MergeDialog } from "./MergeDialog";
import { PayeeDialog } from "./PayeeDialog";
import { PayeeRow } from "./PayeeRow";
import { PayeesTop } from "./PayeesTop";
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
      <PayeesTop
        count={some ? shown.length : null}
        ctrl={key.ctrl}
        searchField={searchField}
        text={text}
        setText={setText}
        startNew={startNew}
      />

      {!some ? (
        <div className="grid flex-1 place-items-center text-center">
          <p className="text-muted">{t("payees.empty")}</p>
        </div>
      ) : (
        <div ref={scroller} id="payees-list-scroller" className="min-h-0 flex-1 overflow-auto">
          <table className="w-full border-separate border-spacing-0 select-none">
            <thead>
              <tr className="h-row text-left text-small font-medium text-muted">
                <th className="border-b border-line px-4 font-medium">{t("payees.columnPayee")}</th>
                <th className="w-[300px] border-b border-line px-4 font-medium">
                  {t("payees.columnCategory")}
                </th>
                <th className="w-[220px] border-b border-line px-4 font-medium">
                  {t("payees.columnNote")}
                </th>
                <th className="w-10 border-b border-line" />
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
            <p className="px-4 py-8 text-center text-muted">{t("payees.noMatch", { text })}</p>
          )}
        </div>
      )}

      {message && (
        <p role="alert" className="mx-3 my-2 text-negative">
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
