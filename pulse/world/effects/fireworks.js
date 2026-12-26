// Rockets rise over the whole picture and open at the top. They open further apart than a third of a second
// and are made of small lights, so nothing large flashes.
import { width } from "../kit.js";

/** @param {number} share How light it is. @param {number} seen Both in percent. */
const night = (share, seen) => `color-mix(in srgb, color-mix(in srgb, var(--skin) ${share}%, var(--night)) ${seen}%, transparent)`;
export const SKY = `linear-gradient(${night(9, 91)}, ${night(14, 75)} 50%, ${night(14, 31)})`;
const ROCKETS = 4, LIGHTS = 30, EVERY_S = 0.75, RISES_S = 0.95, OPEN_S = 1.9, FROM = 88;
const COLOURS = ["var(--spark)", "var(--asks)", "var(--accent)", "var(--done)"];
/** Where they open, from the left of the picture. They take turns, so that no two are close. */
const SPOTS = [0.5, 0.2, 0.72, 0.36, 0.86, 0.1, 0.6];

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function fireworks(el) {
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" fill="none" stroke-linecap="round">${"<path/><path/>".repeat(ROCKETS)}</svg>`);
  const paths = [...el.querySelectorAll("path")];
  const rockets = Array.from({ length: ROCKETS }, (_, i) => ({ glow: paths[2 * i], core: paths[2 * i + 1], shot: -1, t: Infinity, x: 0, y: 0, size: 1 }));
  let time = 0, shots = 0;

  return ({ strength, dt }) => {
    time += dt;
    if (strength > 0 && time > shots * EVERY_S) {
      const next = rockets[shots % ROCKETS];
      Object.assign(next, { shot: shots, t: 0, x: SPOTS[shots % SPOTS.length] * width(), y: 15 + ((shots * 7) % 4) * 4.5, size: 1 + (shots % 3) * 0.2 });
      shots++;
    }
    for (const one of rockets) {
      one.t += dt;
      const open = (one.t - RISES_S) / OPEN_S;
      let d = "";
      if (open < 0) {
        const k = 1 - (1 - one.t / RISES_S) ** 2, y = FROM + (one.y - FROM) * k;
        d = `M${one.x.toFixed(1)} ${y.toFixed(1)}V${Math.min(FROM + 4, y + 1 + 11 * (1 - k)).toFixed(1)}`;
      } else if (open < 1) {
        const far = 15 * one.size * (1 - (1 - open) ** 3), tail = 5 * (1 - open) ** 1.5;
        // It is round on every canvas, but never wider than the picture.
        const fit = Math.min(1, width() / 90);
        for (let i = 0; i < LIGHTS; i++) {
          const a = (i * 2 * Math.PI) / LIGHTS + one.shot, r = far * fit * (i % 3 ? 1 : 0.6);
          const [cos, sin] = [Math.cos(a), Math.sin(a)], fall = 5 * open * open;
          d += `M${(one.x + cos * r).toFixed(1)} ${(one.y + sin * r + fall).toFixed(1)}l${(-cos * tail).toFixed(2)} ${(-sin * tail).toFixed(2)}`;
        }
      }
      const seen = d ? strength * (open < 0 ? 0.9 : 1 - Math.max(0, open) ** 2) : 0;
      const colour = COLOURS[one.shot % COLOURS.length] ?? COLOURS[0];
      for (const [path, look] of /** @type {const} */ ([[one.glow, [colour, 1.7, 0.6]], [one.core, ["var(--text)", 0.5, 1]]])) {
        for (const [name, value] of Object.entries({ d, stroke: look[0], "stroke-width": look[1], opacity: (seen * look[2]).toFixed(2) })) path.setAttribute(name, String(value));
      }
    }
    return strength > 0;
  };
}
