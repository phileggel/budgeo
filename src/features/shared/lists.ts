/** Named items in the alphabetical order of the interface's language (UXC-140). */
export function byName<T extends { name: string }>(items: T[], language: string): T[] {
  const collator = new Intl.Collator(language);
  return [...items].sort((a, b) => collator.compare(a.name, b.name));
}

/**
 * Who is selected once a list changes (UXC-090, UXC-100): the selected item if still shown,
 * else the one after it in the old list, else the one before, else the first shown.
 */
export function nextSelection(
  before: string[],
  after: string[],
  selected: string | null,
): string | null {
  if (after.length === 0) return null;
  if (selected !== null && after.includes(selected)) return selected;
  if (selected === null) return after[0];
  const index = before.indexOf(selected);
  if (index === -1) return after[0];
  const later = before.slice(index + 1).find((id) => after.includes(id));
  if (later) return later;
  const earlier = before
    .slice(0, index)
    .reverse()
    .find((id) => after.includes(id));
  return earlier ?? null;
}
