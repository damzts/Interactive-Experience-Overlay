// @ts-check
// The voice, printed as it is heard. Each column is a short while, as high as it was loud. Paper that is full moves on to the left.
import { animate, offer } from "../../kit.js";

export const LEAVE_MS = 900;
export const COLUMNS = 44;
const COLUMN_MS = 70, HIGH = 20;
/** So strong a push in a column fills half of the height. */
const HALF = 60;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function wave(el, { name }) {
  if (el.firstChild) return;
  el.innerHTML = `<div class="room"><div class="paper"><svg viewBox="0 0 ${COLUMNS * 2} ${HIGH}" preserveAspectRatio="none"><path/></svg></div></div>`;
  const path = /** @type {Element} */ (el.querySelector("path"));
  /** @type {number[]} */
  const highs = [];
  let pushed = 0, waited = 0;
  offer(el, name, { at: (x) => [x, 0], touch: (_, force) => { pushed += Math.abs(force); } });
  const print = () => path.setAttribute("d", highs.map((high, i) => {
    const half = Math.max(0.2, (high * HIGH) / 2 - 0.5);
    return `M${2 * i + 1} ${(HIGH / 2 - half).toFixed(2)}v${(2 * half).toFixed(2)}`;
  }).join(""));
  print();
  animate(el, (dt) => {
    waited += 1000 * dt;
    // The voice wakes the page by itself, so in a silence the paper stands still.
    if (!pushed) return false;
    if (waited < COLUMN_MS) return true;
    highs.push(pushed / (pushed + HALF));
    if (highs.length > COLUMNS) highs.shift();
    pushed = waited = 0;
    print();
    return true;
  });
}
