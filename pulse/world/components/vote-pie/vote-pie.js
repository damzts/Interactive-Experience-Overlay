// @ts-check
// A vote as a ring: each answer has as much of it as its share. The winner gets all of it.
import { from } from "../../facts.js";
import * as pie from "./pie.js";

export const kinds = { pie };

/** Where each answer is on the ring, in hundredths of it. Without a vote there is nothing on it.
 * @param {{ count: number, won: boolean }[]} answers @param {string} state */
export function shares(answers, state) {
  const sizes = answers.map(({ count, won }) => (state === "open" ? Number(count) || 0 : Number(state === "done" && won)));
  const all = sizes.reduce((sum, one) => sum + one, 0) || 1;
  let start = 0;
  return sizes.map((size) => {
    const arc = { start, part: (100 * size) / all };
    start += arc.part;
    return arc;
  });
}

/** The time is in the ring, so the note is told only if it says more, such as how many voters are missing. @param {unknown} note */
const more = (note) => (/\d\D+\d/.test(String(note ?? "")) ? String(note) : "");

export default from({
  vote({ question, text, note, seconds_left, state, answers }) {
    const open = state === "open", arcs = shares(answers, state);
    const rows = answers.map((/** @type {any} */ { call, text, count, won }, /** @type {number} */ i) => ({ call, text, count, won, ...arcs[i] }));
    return [{ kind: "pie", props: { state, question, rows, text: open ? more(note) : text, middle: open ? seconds_left : state === "done" ? "✓" : "✕" } }];
  },
});
