// It blows over the whole picture from the right, and leaves fly by.
import { width } from "../kit.js";

export const AIR = { wind: 1 };
/** @param {number} share How light it is. @param {number} seen Both in percent. */
const air = (share, seen) => `color-mix(in srgb, color-mix(in srgb, color-mix(in oklch, var(--accent) 50%, var(--done)) ${share}%, var(--under)) ${seen}%, transparent)`;
export const SKY = `linear-gradient(${air(36, 94)}, ${air(52, 75)} 50%, ${air(52, 38)})`;
/** One in three stays for as long as it blows. The others only come with its front. */
const LEAVES = 21, STAYS = 3;
/** @param {number} yellow @param {number} share How light it is. Both in percent. */
const dry = (yellow, share) => `color-mix(in srgb, color-mix(in oklch, var(--asks) ${yellow}%, var(--failed)) ${share}%, var(--under))`;
const COLOURS = [dry(80, 88), dry(20, 82), dry(100, 96)];

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function wind(el) {
  const leaf = (/** @type {number} */ i) => `<path d="M-1.5 0 C-0.6 -1.1 0.7 -1 1.5 0 C0.7 0.8 -0.6 0.9 -1.5 0 Z" fill="${COLOURS[Math.floor(i / STAYS) % COLOURS.length]}"/>`;
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" stroke="${dry(50, 22)}" stroke-width="0.2">${Array.from({ length: LEAVES }, (_, i) => leaf(i)).join("")}</svg>`);
  const leaves = [...el.querySelectorAll("path")].map((path, i) => ({
    path, stays: i % STAYS === 0, along: i / LEAVES, high: 2 + Math.random() * 22, far: Math.random() * 100, size: 0.8 + Math.random() * 0.7, turn: i * 50,
  }));

  return ({ strength, front, burst, dt, now }) => {
    for (const one of leaves) {
      const shown = strength > 0 && (one.stays || front !== null);
      one.path.setAttribute("display", shown ? "" : "none");
      if (!shown) continue;
      one.along += dt * (0.2 + 0.06 * one.size + burst * 0.12);
      if (one.along > 1) Object.assign(one, { along: one.along - 1, high: 1 + Math.random() * 23 });
      const x = one.stays ? width() + 8 - one.along * (width() + 16) : (front ?? 0) + Math.sin(one.far) * 26;
      const y = one.stays ? one.high + Math.sin(one.along * 19 + one.turn) * 2.6 : one.far + Math.sin(now / 160 + one.turn) * 4;
      one.path.setAttribute("transform", `translate(${x.toFixed(2)} ${y.toFixed(2)}) rotate(${((now / 4 + one.turn) % 360).toFixed(0)}) scale(${one.size})`);
    }
    return strength > 0;
  };
}
