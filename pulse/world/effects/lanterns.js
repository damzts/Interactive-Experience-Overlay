// Lanterns light up along the line, one after the other from the left. Once all are lit they hang still, and stir
// when something happens.
import { place, width } from "../kit.js";

export const SKY = "linear-gradient(#0d1330d0, #0d133080 50%, #0d133020)";
const MOST = 24, APART = 9.4, FIRST = 6.5, EACH_S = 0.11, LIGHTS_S = 0.7;
const COLOURS = ["var(--asks)", "var(--spark)", "var(--accent)", "var(--done)"];

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function lanterns(el) {
  const one = (/** @type {number} */ i) => `<g stroke-linejoin="round"><circle cy="3.1" r="5" fill="url(#lit${i % COLOURS.length})"/>
    <path d="M0 0 V1.3" stroke="var(--under)" stroke-width="0.4"/><path d="M-1 1.4 H1 C2.3 2 2.3 4.4 1 5 H-1 C-2.3 4.4 -2.3 2 -1 1.4 Z M0 5 V6.2" fill="${COLOURS[i % COLOURS.length]}" stroke="var(--under)" stroke-width="0.3"/>
    <path d="M-0.8 1.4 H0.8 M-0.8 5 H0.8" stroke="var(--under)" stroke-width="0.5"/></g>`;
  const glow = COLOURS.map((c, i) => `<radialGradient id="lit${i}"><stop stop-color="${c}" stop-opacity="0.75"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient>`);
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100"><defs>${glow.join("")}</defs>${Array.from({ length: MOST }, (_, i) => one(i)).join("")}</svg>`);
  const all = [...el.querySelectorAll("g")].map((lantern) => ({ lantern, touched: false }));
  let t = 0;

  return ({ strength, burst, dt, now }) => {
    t += dt;
    const line = place("line"), fit = Math.floor((width() - 14 - FIRST) / APART) + 1;
    all.forEach((one, i) => {
      const lit = Math.min(1, Math.max(0, (t - i * EACH_S) / LIGHTS_S)) * strength;
      one.lantern.setAttribute("display", i < fit && lit > 0 ? "" : "none");
      if (i >= fit || !lit) return;
      const x = FIRST + i * APART, [, y] = line?.at(x) ?? [x, 9];
      if (!one.touched) line?.touch(x, 9);
      one.touched = true;
      // It opens from the line, and is never dark and bright again.
      const sway = burst * 9 * Math.sin(now / 210 + i);
      one.lantern.setAttribute("transform", `translate(${x.toFixed(2)} ${y.toFixed(2)}) rotate(${sway.toFixed(1)}) scale(${(0.3 + 0.7 * lit).toFixed(3)})`);
      one.lantern.setAttribute("opacity", lit.toFixed(2));
    });
    return strength > 0 && (burst > 0 || t < Math.min(fit, MOST) * EACH_S + LIGHTS_S);
  };
}
