// Lanterns light up along the top of the picture, one after the other, each on a string of its own: one for each gift,
// from the middle out. Without a size it is the whole row, from the left. Once all are lit they hang still, and stir when
// something happens.
import { width } from "../kit.js";

/** @param {number} share How light it is. @param {number} seen Both in percent. */
const night = (share, seen) => `color-mix(in srgb, color-mix(in srgb, var(--skin) ${share}%, var(--night)) ${seen}%, transparent)`;
export const SKY = `linear-gradient(${night(14, 82)}, ${night(14, 50)} 50%, ${night(14, 13)})`;
const MOST = 24, FEW = 3, APART = 9.4, FIRST = 6.5, EACH_S = 0.11, LIGHTS_S = 0.7;
/** How far down they hang. */
const LOW = [6, 9.5, 7.5, 11];
const COLOURS = ["var(--asks)", "var(--spark)", "var(--accent)", "var(--done)"];

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function lanterns(el) {
  const one = (/** @type {number} */ i) => `<g stroke-linejoin="round"><circle cy="3.1" r="5" fill="url(#lit${i % COLOURS.length})"/>
    <path d="M0 -20 V1.3" stroke="var(--under)" stroke-width="0.4"/><path d="M-1 1.4 H1 C2.3 2 2.3 4.4 1 5 H-1 C-2.3 4.4 -2.3 2 -1 1.4 Z M0 5 V6.2" fill="${COLOURS[i % COLOURS.length]}" stroke="var(--under)" stroke-width="0.3"/>
    <path d="M-0.8 1.4 H0.8 M-0.8 5 H0.8" stroke="var(--under)" stroke-width="0.5"/></g>`;
  const glow = COLOURS.map((c, i) => `<radialGradient id="lit${i}"><stop stop-color="${c}" stop-opacity="0.75"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient>`);
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100"><defs>${glow.join("")}</defs>${Array.from({ length: MOST }, (_, i) => one(i)).join("")}</svg>`);
  const all = [...el.querySelectorAll("g")];
  /** When each one lights up. One that did stays lit. @type {number[]} */
  const from = all.map(() => Infinity);
  let t = 0, last = -EACH_S;

  return ({ strength, burst, size, dt, now }) => {
    t += dt;
    const fit = Math.min(MOST, Math.floor((width() - 2 * FIRST) / APART) + 1), middle = Math.floor((fit - 1) / 2);
    const many = size === null ? fit : Math.min(fit, Math.max(FEW, size));
    for (let n = 0; n < many; n++) {
      const i = size === null ? n : middle + (n % 2 ? (n + 1) / 2 : -n / 2);
      if (from[i] === Infinity) from[i] = last = Math.max(t, last + EACH_S);
    }
    all.forEach((lantern, i) => {
      const lit = Math.min(1, Math.max(0, (t - from[i]) / LIGHTS_S)) * strength;
      lantern.setAttribute("display", i < fit && lit > 0 ? "" : "none");
      if (i >= fit || !lit) return;
      const x = FIRST + i * APART, y = LOW[i % LOW.length];
      // It opens from its string, and is never dark and bright again.
      const sway = burst * 9 * Math.sin(now / 210 + i);
      lantern.setAttribute("transform", `translate(${x.toFixed(2)} ${y.toFixed(2)}) rotate(${sway.toFixed(1)}) scale(${(0.3 + 0.7 * lit).toFixed(3)})`);
      lantern.setAttribute("opacity", lit.toFixed(2));
    });
    return strength > 0 && (burst > 0 || t < last + LIGHTS_S);
  };
}
