import { useTranslation } from "react-i18next";
import type { PayeeId, PayeeSummary } from "../../bindings";
import { MoreMark } from "../../ui/MoreMark";

/**
 * A payee of the list (PYV): a click selects it, a double click changes it, a right click opens
 * its menu.
 */
export function PayeeRow({
  payee,
  on,
  path,
  menuOpen,
  setSelected,
  setMessage,
  setOpen,
  startChange,
}: {
  payee: PayeeSummary;
  on: boolean;
  path: string | undefined;
  menuOpen: boolean;
  setSelected: (id: PayeeId) => void;
  setMessage: (message: string | null) => void;
  setOpen: (open: { kind: "menu"; payee: PayeeSummary; at: { x: number; y: number } }) => void;
  startChange: (payee: PayeeSummary) => void;
}) {
  const { t } = useTranslation();
  // The row's ground is drawn on its cells, so its ends can be round.
  const ground = on ? "bg-accent-soft" : "group-hover:bg-surface-2";
  return (
    <tr
      id={`payees-row-${payee.payee_id}`}
      aria-selected={on}
      onClick={() => {
        // UXC-360; UXC-240: the view's message stays until the next action.
        setSelected(payee.payee_id);
        setMessage(null);
      }}
      onDoubleClick={() => startChange(payee)}
      onContextMenu={(event) => {
        event.preventDefault();
        setSelected(payee.payee_id);
        setOpen({ kind: "menu", payee, at: { x: event.clientX, y: event.clientY } });
      }}
      className="group h-row"
    >
      <td className={`rounded-l-ui px-4 font-medium ${ground}`}>{payee.name}</td>
      <td className={`px-4 text-muted ${ground}`}>{path ?? t("payees.noCategory")}</td>
      <td className={`px-4 py-1 text-muted ${ground}`}>{payee.note}</td>
      <td className={`rounded-r-ui pr-2 text-right ${ground}`}>
        <MoreMark
          id={`payees-row-${payee.payee_id}-more`}
          label={t("common.moreActions")}
          selected={on}
          open={menuOpen}
          onOpen={(event) => {
            setSelected(payee.payee_id);
            const rect = event.currentTarget.getBoundingClientRect();
            setOpen({
              kind: "menu",
              payee,
              at: { x: rect.right - 240, y: rect.bottom + 4 },
            });
          }}
        />
      </td>
    </tr>
  );
}
