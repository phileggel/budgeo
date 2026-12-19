import { memo } from "react";
import { COLUMNS, NARROW_COLUMNS } from "./columns";
import { DebitCredit } from "./DebitCredit";
import type { SplitLine } from "./presenter";

/**
 * A transaction line of a split transaction, under it (TRV-250): its category and its amount,
 * not its note (TRV-255). It is not an item of the list: a click selects its transaction
 * (TRV-260).
 */
export const SplitLineRow = memo(function SplitLineRow({
  id,
  index,
  line,
  position,
  narrow,
  onSelect,
}: {
  id: string;
  index: number;
  line: SplitLine;
  position: number;
  narrow: boolean;
  onSelect: (id: string) => void;
}) {
  return (
    <tr
      id={`transactions-line-${id}-${index}`}
      aria-rowindex={position}
      onClick={() => onSelect(id)}
      className={`${narrow ? NARROW_COLUMNS : COLUMNS} h-row text-small text-muted`}
    >
      <td />
      <td />
      {/* The lines hang from their transaction: a rule down their left side. */}
      <td className="ml-1.5 flex h-full min-w-0 items-center border-l border-line-strong pl-3">
        <span className="truncate">{line.category}</span>
      </td>
      {!narrow && <td />}
      <DebitCredit amount={line.amount} />
      <td />
      <td />
    </tr>
  );
});
