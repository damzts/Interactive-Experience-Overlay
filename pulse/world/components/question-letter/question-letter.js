// @ts-check
// The question of a viewer on a sheet in three parts. It comes folded, opens, and folds again when the question goes.
import { from } from "../../facts.js";

/** As long as the sheet takes to fold and go. The stylesheet hides the words before that. */
export const LEAVE_MS = 550;
/** How many lines the box has for each letter, squared: the shape of the text's place, and of a letter. */
const SHAPE = 0.15;
const WIDE = /\p{Extended_Pictographic}|[\u1100-\u11ff\u3000-\u9fff\uac00-\ud7af\uff00-\uff60]/u;

/** The stylesheet makes the letters as large as these let it. A wide letter counts as two. @param {string} text */
export function sizes(text) {
  const letters = [...text].reduce((sum, one) => sum + (WIDE.test(one) ? 2 : 1), 0);
  return { letters: Math.max(1, letters), lines: Math.max(1, Math.ceil(Math.sqrt(letters * SHAPE))) };
}

/** The page calls this for every change. An empty question is one that must not be read any more.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export function sheet(el, { title, text, note }) {
  if (!el.firstChild) el.append(...["i", "i", "i", "b", "p", "small"].map((tag) => document.createElement(tag)));
  const said = String(text ?? ""), { letters, lines } = sizes(said);
  [title, said, note].forEach((words, i) => { el.children[3 + i].textContent = String(words ?? ""); });
  el.toggleAttribute("data-shut", !said);
  el.toggleAttribute("data-short", lines < 3);
  el.style.setProperty("--letters", String(letters));
  el.style.setProperty("--lines", String(lines));
}

export const kinds = { sheet: { default: sheet, LEAVE_MS } };
export default from({ question: () => [{ kind: "sheet" }] });
