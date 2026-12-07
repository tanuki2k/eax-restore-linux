// The search both game lists use. It narrows and leaves the order alone, so the
// chosen sort still holds while typing. It only guesses when the words as typed
// find nothing: guessing beside real matches puts strangers among them.

/** Lower case, no accents, and punctuation inside a word dropped ("F.E.A.R." is "fear"). */
function words(text: string): string[] {
  return text
    .normalize("NFD")
    .replace(/\p{Mark}/gu, "")
    .toLowerCase()
    .replace(/['’.]/g, "")
    .split(/[^\p{Letter}\p{Number}]+/u)
    .filter(Boolean);
}

/**
 * The typed letters in order, from the start of a word, each one either further
 * along the same word or the first letter of a later word ("bshock", "kotor").
 */
function abbreviates(typed: string, name: string[]): boolean {
  const failed = new Set<string>();
  const from = (t: number, w: number, at: number): boolean => {
    if (t === typed.length) return true;
    const state = `${t},${w},${at}`;
    if (failed.has(state)) return false;
    for (let i = at + 1; i < name[w].length; i++) {
      if (name[w][i] === typed[t] && from(t + 1, w, i)) return true;
    }
    for (let n = w + 1; n < name.length; n++) {
      if (name[n][0] === typed[t] && from(t + 1, n, 0)) return true;
    }
    failed.add(state);
    return false;
  };
  return name.some((word, w) => word[0] === typed[0] && from(1, w, 0));
}

/** How many slips turn `typed` into some beginning of `word`; two swapped letters are one. */
function slips(typed: string, word: string): number {
  let before: number[] = [];
  let last = Array.from({ length: word.length + 1 }, (_, j) => j);
  for (let i = 1; i <= typed.length; i++) {
    const row = [i];
    for (let j = 1; j <= word.length; j++) {
      const same = typed[i - 1] === word[j - 1];
      row[j] = Math.min(last[j] + 1, row[j - 1] + 1, last[j - 1] + (same ? 0 : 1));
      if (i > 1 && j > 1 && typed[i - 1] === word[j - 2] && typed[i - 2] === word[j - 1]) {
        row[j] = Math.min(row[j], before[j - 2] + 1);
      }
    }
    before = last;
    last = row;
  }
  return Math.min(...last);
}

/** Inside one word, or run together from a word's start ("doom3", "deusex"). */
function asTyped(typed: string, name: string[]): boolean {
  return name.some((word, i) => word.includes(typed) || name.slice(i).join("").startsWith(typed));
}

function guessed(typed: string, name: string[]): boolean {
  if (asTyped(typed, name)) return true;
  // Two letters or a number say too little to guess from.
  if (typed.length < 3 || /^\d+$/.test(typed)) return false;
  if (abbreviates(typed, name)) return true;
  if (typed.length < 4) return false;
  const allowed = typed.length < 8 ? 1 : 2;
  // The first letter is rarely the wrong one, and holding to it keeps strangers out.
  return name.some((word) => word[0] === typed[0] && slips(typed, word) <= allowed);
}

/** The items whose names have every typed word, or else come close to it. */
export function search<T>(items: T[], query: string, nameOf: (item: T) => string): T[] {
  const typed = words(query);
  const pick = (test: (typed: string, name: string[]) => boolean) =>
    items.filter((item) => {
      const name = words(nameOf(item));
      return typed.every((t) => test(t, name));
    });
  const exact = pick(asTyped);
  return exact.length ? exact : pick(guessed);
}
