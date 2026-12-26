// It rains from the top of the picture.
import { width } from "../kit.js";

export const AIR = { wet: 1 };
/** @param {number} share How light it is. @param {number} seen Both in percent. */
const cloud = (share, seen) => `color-mix(in srgb, color-mix(in srgb, color-mix(in oklch, var(--accent) 40%, var(--skin)) ${share}%, var(--under)) ${seen}%, transparent)`;
export const SKY = `linear-gradient(${cloud(19, 95)}, ${cloud(28, 80)} 50%, ${cloud(28, 40)})`;
const WATER = "color-mix(in oklch, var(--accent) 30%, var(--wire))";
const DROPS = 150, FALLING = 110;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function rain(el) {
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" fill="none" stroke-linecap="round">
    <defs><linearGradient id="fall" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="0" y2="42"><stop offset="0.45" stop-color="${WATER}"/><stop offset="1" stop-color="${WATER}" stop-opacity="0"/></linearGradient></defs>
    <path stroke="url(#fall)" stroke-width="0.46"/><path stroke="${WATER}" stroke-width="0.6" opacity="0.8"/></svg>`);
  const [falling, crossing] = el.querySelectorAll("path");
  const fade = /** @type {Element} */ (el.querySelector("linearGradient"));
  const wide = () => width() + 17;
  const drops = Array.from({ length: DROPS }, () => ({ x: Math.random(), y: Math.random() * 100, fast: 0.8 + Math.random() * 0.45 }));

  return ({ strength, low, front, dt }) => {
    let all = "", curtain = "";
    // As dense on a narrow picture as on a wide one.
    const many = FALLING * strength * Math.min(1, wide() / 195);
    drops.forEach((drop, i) => {
      drop.y += dt * 95 * drop.fast;
      drop.x -= (dt * 14 * drop.fast) / wide();
      if (drop.y > 100) Object.assign(drop, { y: drop.y - 104, x: Math.random() });
      const x = drop.x * wide() - 5;
      if (i < many && drop.y < 42 * low) all += `M${x.toFixed(1)} ${drop.y.toFixed(1)}l-.8 ${(5 * drop.fast).toFixed(1)}`;
      if (front === null) return;
      for (const n of [0, 1, 2]) {
        const cx = (x + 5 + n * 61) % wide(), near = 1 - Math.abs(cx - front) / 34;
        if (near > 0.05) curtain += `M${cx.toFixed(1)} ${((drop.y + n * 37) % 104).toFixed(1)}l${(-2.4 * near).toFixed(1)} ${(14 * near * drop.fast).toFixed(1)}`;
      }
    });
    falling.setAttribute("d", all);
    crossing.setAttribute("d", curtain);
    fade.setAttribute("y2", String(42 * low));
    return strength > 0;
  };
}
