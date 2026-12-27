// @ts-check
// The middle. A voice drives waves around its edge, and it says what was used or how many came.
import { animate, offer } from "../../kit.js";

const N = 48, R = 29, STEP = 1 / 120;
/** How fast a wave goes round, how hard the edge is pulled back, how soon it is over, and how far it may go. */
const SPEED = 900, PULL = 90, DRAG = 4, MOST = 5;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function core(el, { name, large, small, works, raid }) {
  if (!el.firstChild) {
    el.innerHTML = '<svg viewBox="-100 -100 200 200"><path/><circle r="5"/></svg><div><b></b><small></small></div>';
    edge(el, name, /** @type {Element} */ (el.querySelector("path")));
  }
  const [big, little] = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.lastElementChild).children]);
  big.textContent = large;
  little.textContent = small;
  el.toggleAttribute("data-bare", !large);
  el.style.setProperty("--letters", String(Math.max(4, large.length)));
  el.toggleAttribute("data-works", works);
  el.toggleAttribute("data-raid", raid);
}

/** @param {HTMLElement} el @param {string} name What a voice calls it. @param {Element} path */
function edge(el, name, path) {
  const y = new Float64Array(N), v = new Float64Array(N);
  const touch = (/** @type {number} */ x, /** @type {number} */ force) => {
    for (let i = -2; i <= 2; i++) v[(Math.round(x) + i + N) % N] -= (1.6 * force) / (1 + Math.abs(i));
  };
  // Spots go round from the top. A voice touches four before the end, which is the bottom.
  offer(el, name, { at: (x) => [x, 0], ends: () => [0, N / 2 + 4], touch });
  animate(el, (dt) => {
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) {
      const h = Math.min(STEP, left);
      for (let i = 0; i < N; i++) v[i] += h * (SPEED * (y[(i + N - 1) % N] + y[(i + 1) % N] - 2 * y[i]) - PULL * y[i] - DRAG * v[i]);
      for (let i = 0; i < N; i++) {
        y[i] += h * v[i];
        busy ||= Math.abs(y[i]) > 0.03 || Math.abs(v[i]) > 0.4;
      }
    }
    if (!busy) [y, v].forEach((all) => all.fill(0));
    path.setAttribute("d", `M${Array.from(y, (high, i) => {
      const far = R + MOST * Math.tanh(high / MOST), turn = (2 * Math.PI * i) / N;
      return `${(far * Math.sin(turn)).toFixed(2)} ${(-far * Math.cos(turn)).toFixed(2)}`;
    }).join("L")}Z`);
    return busy;
  });
}
