import { Amount } from "../../ui/Amount";
import { amountColumn } from "./presenter";

/**
 * TRV-280: an amount without its sign, in the Debit column when it is negative or zero, in the
 * Credit column when it is positive, as its rounded value says; the other column empty.
 */
export function DebitCredit({ amount }: { amount: number }) {
  const credit = amountColumn(amount) === "credit";
  return (
    <>
      <td className="text-right">{!credit && <Amount amount={amount} kind="column" />}</td>
      <td className="text-right">{credit && <Amount amount={amount} kind="column" />}</td>
    </>
  );
}
