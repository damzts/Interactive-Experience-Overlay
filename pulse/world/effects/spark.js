// A small light runs down the line to the pole, and the line trembles where it passes. It has no sky, because it comes often.
import { place, width } from "../kit.js";

const RUNS_S = 2.3, TAIL = 13, STEP = 1.3;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function spark(el) {
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" stroke-linecap="round">
    <defs><radialGradient id="glow"><stop stop-color="var(--spark)" stop-opacity="0.9"/><stop offset="0.3" stop-color="var(--spark)" stop-opacity="0.35"/><stop offset="1" stop-color="var(--spark)" stop-opacity="0"/></radialGradient></defs>
    <path fill="none" stroke="var(--spark)" stroke-width="0.9"/>
    <g><circle r="6" fill="url(#glow)"/><path d="M0 -2.6 L0.6 -0.6 L2.6 0 L0.6 0.6 L0 2.6 L-0.6 0.6 L-2.6 0 L-0.6 -0.6 Z" fill="#fff" stroke="var(--spark)" stroke-width="0.35"/></g></svg>`);
  const tail = /** @type {Element} */ (el.querySelector("path"));
  const head = /** @type {Element} */ (el.querySelector("g"));
  let t = 0;

  return ({ strength, dt }) => {
    t += dt / RUNS_S;
    const line = place("line"), end = line ? width() - 13 : width();
    const at = (/** @type {number} */ x) => line?.at(x) ?? [x, 9];
    const x = Math.min(1, t) * end, over = Math.max(0, t - 1) * 4;
    const seen = strength > 0 ? Math.max(0, 1 - over) : 0;
    let way = "";
    for (let back = 0; back < TAIL && x - back > 0; back += STEP) way += `${way ? "L" : "M"}${at(x - back).map((n) => n.toFixed(2)).join(" ")}`;
    tail.setAttribute("d", way);
    tail.setAttribute("opacity", (0.7 * seen).toFixed(2));
    const [hx, hy] = at(x);
    head.setAttribute("transform", `translate(${hx.toFixed(2)} ${hy.toFixed(2)}) rotate(${(t * 300).toFixed(0)}) scale(${(1 + over).toFixed(2)})`);
    head.setAttribute("opacity", seen.toFixed(2));
    if (t < 1) line?.touch(x, 110 * dt);
    return seen > 0;
  };
}
