// A bad connection: the picture tears whenever something happens. In between it is still.
import { width } from "../kit.js";

/** @param {number} share How much of the colour of small lights is in it. @param {number} seen Both in percent. */
const dark = (share, seen) => `color-mix(in srgb, color-mix(in srgb, color-mix(in oklch, var(--spark) 50%, var(--skin)) ${share}%, var(--night)) ${seen}%, transparent)`;
export const SKY = `repeating-linear-gradient(${dark(0, 67)} 0 0.35vh, transparent 0.35vh 0.9vh), linear-gradient(${dark(12, 95)}, ${dark(12, 63)})`;
const BARS = 16, AFTER = 7;
/** What is large changes less than three times a second, because faster flashes can harm viewers. */
const SLOW_MS = 350;

/** The same number from 0 to 1 for the same `n`. @param {number} n */
const pick = (n) => Math.abs(Math.sin(n * 12.9) * 43758.5) % 1;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function noise(el) {
  const colours = ["var(--accent)", "var(--spark)", "var(--text)"];
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100">${Array.from({ length: BARS }, (_, i) => `<rect fill="${colours[i % 3]}"/>`).join("")}</svg>`);
  const bars = [...el.querySelectorAll("rect")];

  return ({ strength, front, burst, now }) => {
    const tears = burst * strength, slow = Math.floor(now / SLOW_MS);
    bars.forEach((bar, i) => {
      const shown = front !== null || (i < AFTER && tears > 0.1);
      bar.setAttribute("display", shown ? "" : "none");
      if (!shown) return;
      const a = pick(i + 1 + slow * 0.6), b = pick(i + 41 + slow * 0.6);
      const at = front !== null
        ? { x: front - 12 + b * 24, y: a * 100, width: 6 + b * 24, height: 0.6 + b * 1.8, opacity: 0.55 }
        : { x: a * (width() - 12), y: 2 + b * 20, width: 3 + b * 12, height: 0.7, opacity: 0.6 * tears };
      for (const [name, value] of Object.entries(at)) bar.setAttribute(name, value.toFixed(2));
    });
    return front !== null || tears > 0;
  };
}
