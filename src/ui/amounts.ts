// An amount as the core gives it (ACC-010): euros as a whole number of hundred-thousandths,
// five decimals. What the owner sees and types has two (UXC-335, ACC-015).

/** How many of an amount's units make one cent. */
const UNITS_PER_CENT = 1_000;

/**
 * An amount in whole cents, as a view shows it (UXC-335): rounded to the nearest cent, a half
 * cent away from zero. An amount that rounds to zero is 0, never a negative zero.
 */
export function shownCents(amount: number): number {
  const cents = Math.round(Math.abs(amount) / UNITS_PER_CENT);
  return amount < 0 && cents !== 0 ? -cents : cents;
}

/** An amount of whole cents, as the owner gives one (ACC-015), in the core's units. */
export function fromCents(cents: number): number {
  return cents * UNITS_PER_CENT;
}
