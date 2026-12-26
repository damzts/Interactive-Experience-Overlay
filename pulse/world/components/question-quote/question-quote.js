// @ts-check
// The question of a viewer as a quote in large letters, with nothing behind them.
import { from } from "../../facts.js";

/** As long as the marks take to fade. The stylesheet hides the words before that. */
export const LEAVE_MS = 400;
/** How many lines the box has for each letter, squared: the shape of the text's place, and of a letter. */
const SHAPE = 0.16;
const WIDE = /\p{Extended_Pictographic}|[\u1100-\u11ff\u3000-\u9fff\uac00-\ud7af\uff00-\uff60]/u;

/** The stylesheet makes the letters as large as these let it. A wide letter counts as two. @param {string} text */
export function sizes(text) {
  const letters = [...text].reduce((sum, one) => sum + (WIDE.test(one) ? 2 : 1), 0);
  return { letters: Math.max(1, letters), lines: Math.max(1, Math.ceil(Math.sqrt(letters * SHAPE))) };
}

/** The page calls this for every change. An empty question is one that must not be read any more.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export function quote(el, { title, text, note }) {
  // The mark, the question, who asks and the note.
  if (!el.firstChild) el.append(...["i", "p", "b", "small"].map((tag) => document.createElement(tag)));
  const said = String(text ?? ""), { letters, lines } = sizes(said);
  const [mark, large, who, thought] = el.children;
  mark.textContent = "“";
  [[large, said], [who, title], [thought, note]].forEach(([one, words]) => { one.textContent = String(words ?? ""); });
  el.toggleAttribute("data-shut", !said);
  el.style.setProperty("--letters", String(letters));
  el.style.setProperty("--lines", String(lines));
}

export const kinds = { quote: { default: quote, LEAVE_MS } };
export default from({ question: () => [{ kind: "quote" }] });
