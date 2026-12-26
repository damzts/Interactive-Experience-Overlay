// @ts-check
// One thing on the paper. It comes out of the printer from below, and when it is over it is torn off and falls.
import card from "../../kinds/card.js";

/** As long as `receipt-fall` in receipt.css. */
export const LEAVE_MS = 900;
/** A stroke is a vote, as long as the longest row has no more than so many. Then each stands for several. */
const STROKES = 15;
/** @type {Record<string, string>} */
const STAMPS = { done: "✓", failed: "✕" };

/** @param {string} tag @param {string} name */
const make = (tag, name) => Object.assign(document.createElement(tag), { className: name });

/** How many strokes each count has. One that has any vote has at least one. @param {number[]} counts */
export function strokes(counts) {
  const each = Math.max(1, Math.max(0, ...counts) / STROKES);
  return counts.map((count) => Math.ceil(count / each));
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function slip(el, props) {
  if (!el.firstChild) {
    const [room, paper] = [make("div", "room"), make("div", "paper")];
    paper.append(make("div", "said"), make("i", "stamp"), make("div", "rows"), make("i", "used"));
    room.append(paper);
    el.append(room);
  }
  const [said, stamp, rows, used] = /** @type {HTMLElement[]} */ ([.../** @type {any} */ (el.firstElementChild).firstElementChild.children]);
  const { of, tone, small } = props;
  card(said, props);
  Object.assign(el.dataset, { of, tone: String(tone ?? "") });
  el.toggleAttribute("data-small", Boolean(small));
  // The stylesheet makes a large number smaller if it is long.
  el.style.setProperty("--letters", String(String(props.title ?? "").length));
  stamp.textContent = of === "job" ? STAMPS[tone] ?? "" : of === "vote" && tone === "failed" ? STAMPS.failed : "";
  used.hidden = typeof props.used !== "number";
  used.style.setProperty("--part", String(Math.min(1, Math.max(0, props.used || 0))));
  tally(rows, props.rows ?? []);
}

/** Strokes in fives, one row for each answer. @param {HTMLElement} rows @param {{ call: string, text: string, count: number, won: boolean }[]} answers */
function tally(rows, answers) {
  const drawn = strokes(answers.map(({ count }) => count));
  while (rows.children.length > answers.length) rows.lastElementChild?.remove();
  answers.forEach(({ call, text, count, won }, i) => {
    const row = /** @type {HTMLElement} */ (rows.children[i] ?? rows.appendChild(document.createElement("p")));
    if (!row.firstChild) row.append(...["b", "span", "strong", "em"].map((tag) => document.createElement(tag)), make("i", "stamp"));
    [call, text, count].forEach((one, n) => { row.children[n].textContent = String(one); });
    row.children[4].textContent = won ? STAMPS.done : "";
    const marks = row.children[3], fives = Math.ceil(drawn[i] / 5);
    while (marks.children.length > fives) marks.lastElementChild?.remove();
    while (marks.children.length < fives) marks.append(document.createElement("i"));
    [...marks.children].forEach((five, n) => { /** @type {HTMLElement} */ (five).dataset.n = String(Math.min(5, drawn[i] - 5 * n)); });
  });
}
