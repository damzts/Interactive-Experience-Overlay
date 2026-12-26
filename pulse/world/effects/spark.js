// A small light runs along the top of the picture, from the left to the right, and a few in a row for several followers.
// It has no sky, because it comes often.
import { width } from "../kit.js";

/** So many run for one cause at most, and so many are there at once. A light has left before its turn comes again. */
const FEW = 5, LIGHTS = 8;
const RUNS_S = 2.3, EVERY_S = 0.36, TAIL = 13, STEP = 1.3;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function spark(el) {
  const tail = `<path fill="none" stroke="var(--spark)" stroke-width="0.9" opacity="0"/>`;
  const head = `<g opacity="0"><circle r="6" fill="url(#glow)"/><path d="M0 -2.6 L0.6 -0.6 L2.6 0 L0.6 0.6 L0 2.6 L-0.6 0.6 L-2.6 0 L-0.6 -0.6 Z" fill="var(--text)" stroke="var(--spark)" stroke-width="0.35"/></g>`;
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" stroke-linecap="round">
    <defs><radialGradient id="glow"><stop stop-color="var(--spark)" stop-opacity="0.9"/><stop offset="0.3" stop-color="var(--spark)" stop-opacity="0.35"/><stop offset="1" stop-color="var(--spark)" stop-opacity="0"/></radialGradient></defs>
    ${tail.repeat(LIGHTS)}${head.repeat(LIGHTS)}</svg>`);
  const [tails, heads] = [el.querySelectorAll("svg > path"), el.querySelectorAll("svg > g")];
  /** How far each one is. At 1 it has crossed the picture. */
  const way = Array.from({ length: LIGHTS }, () => Infinity);
  let known = 0, waiting = 0, sent = 0, since = Infinity;

  return ({ strength, size, dt }) => {
    const causes = size || 1;
    if (causes !== known) waiting = Math.min(FEW, waiting + (causes > known ? causes - known : causes));
    known = causes;
    since += dt;
    if (waiting && since >= EVERY_S) {
      way[sent++ % LIGHTS] = since = 0;
      waiting--;
    }
    const at = (/** @type {number} */ x) => [x, 8 + 2 * Math.sin(x / 11)];
    let runs = false;
    way.forEach((before, i) => {
      if (before === Infinity) return;
      const t = before + dt / RUNS_S, x = Math.min(1, t) * width(), over = Math.max(0, t - 1) * 4;
      const seen = strength > 0 ? Math.max(0, 1 - over) : 0;
      let line = "";
      for (let back = 0; back < TAIL && x - back > 0; back += STEP) line += `${line ? "L" : "M"}${at(x - back).map((n) => n.toFixed(2)).join(" ")}`;
      tails[i].setAttribute("d", line);
      tails[i].setAttribute("opacity", (0.7 * seen).toFixed(2));
      const [hx, hy] = at(x);
      heads[i].setAttribute("transform", `translate(${hx.toFixed(2)} ${hy.toFixed(2)}) rotate(${(t * 300).toFixed(0)}) scale(${(1 + over).toFixed(2)})`);
      heads[i].setAttribute("opacity", seen.toFixed(2));
      way[i] = seen ? t : Infinity;
      runs ||= seen > 0;
    });
    return runs || (strength > 0 && waiting > 0);
  };
}
