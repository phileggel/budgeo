import type { MigrationAnswers, PreviewWording, WordingBecomes } from "../../bindings";

/** Where IMV-410 cuts a name; the core still checks it (ACC-020). */
const NAME_MAX = 100;

export const NO_ANSWERS: MigrationAnswers = { matches: [], wordings: [], new_accounts: [] };

/** The answer given about the move at `position`: its other side, null for none of them. */
export function matchOf(answers: MigrationAnswers, position: number): number | null | undefined {
  const found = answers.matches.find((match) => match.position === position);
  return found && (found.other_side ?? null);
}

/** IMV-370: the move at `position` answered; "Choose…" (undefined) takes its answer back. */
export function matched(
  answers: MigrationAnswers,
  position: number,
  otherSide: number | null | undefined,
): MigrationAnswers {
  const matches = answers.matches.filter((match) => match.position !== position);
  if (otherSide !== undefined) matches.push({ position, other_side: otherSide });
  return { ...answers, matches };
}

/** IMP-390: whether a candidate is chosen already for another move than the one at `position`. */
export function takenElsewhere(answers: MigrationAnswers, position: number, candidate: number) {
  return answers.matches.some(
    (match) => match.position !== position && match.other_side === candidate,
  );
}

/**
 * As the core tells them apart (IMP-340), only to show an answer beside its wording: the core
 * matches them itself. Wordings differ by neither their case, nor their accents, nor the
 * spaces around.
 */
function sameWording(one: string, other: string) {
  return wordingKey(one) === wordingKey(other);
}

function wordingKey(wording: string) {
  return wording.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();
}

export function answerOf(answers: MigrationAnswers, wording: string): WordingBecomes | undefined {
  return answers.wordings.find((answer) => sameWording(answer.wording, wording))?.becomes;
}

/** IMV-370: a wording answered; "Choose…" (undefined) takes its answer back. */
export function answered(
  answers: MigrationAnswers,
  wording: string,
  becomes: WordingBecomes | undefined,
): MigrationAnswers {
  const wordings = answers.wordings.filter((answer) => !sameWording(answer.wording, wording));
  if (becomes) wordings.push({ wording, becomes });
  return { ...answers, wordings };
}

/** IMV-360, IMV-410, IMV-420: a wording attached to a new investment, with its starting values. */
export function withNewInvestment(
  answers: MigrationAnswers,
  wording: string,
  accountGroups: string[],
): MigrationAnswers {
  const added = {
    // Characters, not UTF-16 units: the core counts characters.
    name: Array.from(wording).slice(0, NAME_MAX).join(""),
    account_group: accountGroups[accountGroups.length - 1] ?? "",
  };
  return answered({ ...answers, new_accounts: [...answers.new_accounts, added] }, wording, {
    kind: "new_account",
    new_account: answers.new_accounts.length,
  });
}

/** A new investment's name or account group changed, for every wording attached to it. */
export function newInvestmentChanged(
  answers: MigrationAnswers,
  at: number,
  change: { name?: string; account_group?: string },
): MigrationAnswers {
  const new_accounts = answers.new_accounts.map((account, index) =>
    index === at ? { ...account, ...change } : account,
  );
  return { ...answers, new_accounts };
}

/**
 * The new investments in use, each with the wording that shows its name and its account group:
 * the first attached to it (IMP-360).
 */
export function newInvestments(
  answers: MigrationAnswers,
  wordings: PreviewWording[],
): { at: number; name: string; shownBy: string }[] {
  return answers.new_accounts.flatMap(({ name }, at) => {
    const first = wordings.find(({ wording }) => {
      const becomes = answerOf(answers, wording);
      return becomes?.kind === "new_account" && becomes.new_account === at;
    });
    return first ? [{ at, name, shownBy: first.wording }] : [];
  });
}

/** IMV-350: the wordings whose suggestion is not answered yet. */
export function openSuggestions(answers: MigrationAnswers, wordings: PreviewWording[]) {
  return wordings.filter(({ wording, suggestion }) => suggestion && !answerOf(answers, wording));
}

/** IMV-350: every suggestion not answered yet accepted. */
export function suggestionsAccepted(
  answers: MigrationAnswers,
  wordings: PreviewWording[],
): MigrationAnswers {
  return openSuggestions(answers, wordings).reduce(
    (all, { wording, suggestion }) =>
      answered(all, wording, { kind: "listed_account", account_name: suggestion ?? "" }),
    answers,
  );
}
