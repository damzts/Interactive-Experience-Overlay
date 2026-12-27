// @ts-check
// Words beside the instrument. A small picture before them shows which ring, or that it is the core.
import card from "../card.js";
import { place } from "./ring.js";

/** As long as it takes to close. */
export const LEAVE_MS = 350;

const svg = (/** @type {string} */ inner) => `<svg viewBox="-100 -100 200 200" aria-hidden="true">${inner}</svg>`;
const RING = svg('<circle r="66" pathLength="100"/><circle r="66" pathLength="100" data-lit/>');
const DIAL = svg([14, 38, 62, 86].map((r) => `<circle r="${r}"/>`).join(""));

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function plate(el, props) {
  if (!el.firstChild) el.innerHTML = `<div><div class="card"><i>${DIAL}</i><div class="said"></div><div class="rows"></div></div></div>`;
  const box = /** @type {HTMLElement} */ (el.firstElementChild?.firstElementChild);
  const [mark, said, rows] = /** @type {HTMLElement[]} */ ([...box.children]);
  card(said, props);
  box.dataset.tone = props.tone === "open" ? "asks" : String(props.tone ?? "");
  el.dataset.of = String(props.of ?? "");
  el.style.setProperty("--who", props.color ?? "");
  el.toggleAttribute("data-small", Boolean(props.small));
  const at = props.core ? 0 : typeof props.slot === "number" ? props.slot + 1 : -1;
  mark.hidden = at < 0;
  [...mark.querySelectorAll("circle")].forEach((one, i) => one.toggleAttribute("data-lit", i === at));
  /** @type {{ call: string, text: string, count: number, won: boolean, arc: { from: number, part: number, nth: number } }[]} */
  const answers = props.rows ?? [];
  while (rows.children.length > answers.length) rows.lastElementChild?.remove();
  answers.forEach(({ call, text, count, arc, won }, i) => {
    const row = /** @type {HTMLElement} */ (rows.children[i] ?? rows.appendChild(document.createElement("p")));
    if (!row.firstChild) row.innerHTML = `<i>${RING}</i><b></b><span></span><strong></strong>`;
    row.toggleAttribute("data-won", won);
    place(/** @type {SVGElement} */ (row.querySelector("[data-lit]")), arc, true);
    [call, text, count].forEach((one, n) => { row.children[n + 1].textContent = String(one); });
  });
}
