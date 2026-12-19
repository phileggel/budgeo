import type { ReactNode } from "react";

/** A balance of the band: its label and its amount; the main one is the larger. */
export type BandBalance = { label: string; amount: ReactNode; main?: boolean };

/**
 * The cobalt band at the top of a view: its title, what it sits under (a way back, for an
 * account), and on the right its balances, or a text of its own (`aside`).
 */
export function Band({
  title,
  above,
  balances = [],
  aside,
}: {
  title: ReactNode;
  above?: ReactNode;
  balances?: BandBalance[];
  aside?: ReactNode;
}) {
  return (
    <header className="band flex min-h-[74px] shrink-0 items-center justify-between gap-6 rounded-band bg-band px-[18px] py-3 text-on-band">
      <div className="min-w-0">
        {above && <div className="text-small text-on-band-muted">{above}</div>}
        <h1 className="truncate text-title font-semibold">{title}</h1>
      </div>
      {aside}
      {balances.length > 0 && (
        <dl className="flex shrink-0 items-end gap-7">
          {balances.map((balance) => (
            <div key={balance.label} className="text-right">
              <dt className="text-small text-on-band-muted">{balance.label}</dt>
              <dd
                className={`m-0 font-semibold ${balance.main ? "text-balance leading-tight" : "text-[17px]"}`}
              >
                {balance.amount}
              </dd>
            </div>
          ))}
        </dl>
      )}
    </header>
  );
}
