// @ts-check
// Words for a board where every letter has a cell of its own.

export const COLS = 40;
/** A cell that is all colour. */
export const FULL = "█";

/** Some words on a row, from the column `at`. `loud` ones have the colour of the tone.
 * @typedef {{ at: number, text: string, loud?: boolean }} Words */
/** `part` is how far the bar below it goes, from 0 to 1. @typedef {{ words: Words[], tone?: string, part?: number }} Row */

const signs = new Intl.Segmenter();
/** What takes one cell each, so that no accent and no emoji is torn. @param {unknown} text */
export const letters = (text) => Array.from(signs.segment(String(text ?? "").normalize("NFC")), ({ segment }) => segment);

/** As lines of at most `width` letters. Only a word that is longer than that is divided. Without any words there is no line.
 * @param {unknown} text @param {number} width @returns {string[]} */
export function wrap(text, width) {
  /** @type {string[]} */
  const lines = [];
  for (const line of String(text ?? "").toLocaleUpperCase().split("\n")) {
    /** @type {string[]} */
    let now = [];
    for (const word of line.split(/\s+/).filter(Boolean)) {
      let rest = letters(word);
      if (now.length && now.length + 1 + rest.length <= width) {
        now.push(" ", ...rest);
        continue;
      }
      if (now.length) lines.push(now.join(""));
      for (; rest.length > width; rest = rest.slice(width)) lines.push(rest.slice(0, width).join(""));
      now = rest;
    }
    if (now.length) lines.push(now.join(""));
  }
  return lines;
}

/** @template T @param {T[]} all @param {number} size @returns {T[][]} At least one, which may be empty. */
export const chunks = (all, size) => Array.from({ length: Math.max(1, Math.ceil(all.length / size)) }, (_, i) => all.slice(i * size, (i + 1) * size));

/** So that it ends at the right edge. @param {string} text @param {boolean} [loud] @returns {Words} */
export const right = (text, loud) => ({ at: COLS - letters(text).length, text, loud });

/** What each cell of a row has. @param {Row | undefined} row @returns {{ letter: string, loud: boolean }[]} */
export function cells(row) {
  const all = Array.from({ length: COLS }, () => ({ letter: "", loud: false }));
  for (const { at, text, loud = false } of row?.words ?? []) {
    letters(text).forEach((letter, i) => { if (all[at + i] && letter !== " ") all[at + i] = { letter, loud }; });
  }
  return all;
}

/** Three cells wide and five high, a bit for each. @type {Record<string, number[]>} */
const LARGE = {
  "+": [0, 2, 7, 2, 0], 0: [7, 5, 5, 5, 7], 1: [2, 6, 2, 2, 7], 2: [7, 1, 7, 4, 7], 3: [7, 1, 7, 1, 7], 4: [5, 5, 7, 1, 1],
  5: [7, 4, 7, 1, 7], 6: [7, 4, 7, 5, 7], 7: [7, 1, 1, 1, 1], 8: [7, 5, 7, 5, 7], 9: [7, 5, 7, 1, 7],
};

/** A number over five rows, in the middle, with a row free above and below. @param {string} number @returns {Row[]} */
export function large(number) {
  const shapes = [...number].map((sign) => LARGE[sign]).filter(Boolean);
  const wide = [2, 1].find((times) => shapes.length * 4 * times - times <= COLS) ?? 1;
  const from = Math.max(0, Math.floor((COLS - shapes.length * 4 * wide + wide) / 2));
  const rows = LARGE[0].map((_, y) => ({
    tone: "done",
    words: [{ at: from, loud: true, text: shapes.map((shape) => [4, 2, 1, 0].map((bit) => (shape[y] & bit ? FULL : " ").repeat(wide)).join("")).join("") }],
  }));
  return [{ words: [] }, ...rows, { words: [] }];
}
