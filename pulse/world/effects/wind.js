// It blows from the pole over the whole picture: the line waves, leaves fly by, and chat and the persona lean.
import { air, dress, place, width } from "../kit.js";

export const SKY = "linear-gradient(#1d5a5ef0, #2b7a78c0 50%, #2b7a7860)";
/** One in three stays for as long as it blows. The others only come with its front. */
const LEAVES = 21, STAYS = 3;
const COLOURS = ["#e8a13c", "#d9642e", "#f0c65a"];

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function wind(el) {
  const leaf = (/** @type {number} */ i) => `<path d="M-1.5 0 C-0.6 -1.1 0.7 -1 1.5 0 C0.7 0.8 -0.6 0.9 -1.5 0 Z" fill="${COLOURS[Math.floor(i / STAYS) % COLOURS.length]}"/>`;
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" stroke="#4a2a10" stroke-width="0.2">${Array.from({ length: LEAVES }, (_, i) => leaf(i)).join("")}</svg>`);
  const leaves = [...el.querySelectorAll("path")].map((path, i) => ({
    path, stays: i % STAYS === 0, along: i / LEAVES, high: 2 + Math.random() * 22, far: Math.random() * 100, size: 0.8 + Math.random() * 0.7, turn: i * 50,
  }));
  let blows = 0, time = 0;
  place("line")?.bend(el, (x) => Math.sin(x * 0.09 + time / 190) * blows * 0.35);

  return ({ strength, front, burst, dt, now }) => {
    time = now;
    blows = strength * (0.55 + 0.45 * Math.sin(now / 610) + burst);
    if (front !== null) place("line")?.touch(front, 560 * dt);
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

    air.wind = strength;
    const sway = strength * (1.2 + 0.9 * Math.sin(now / 400));
    dress("chat", { transform: strength ? `skewX(${(-5 * strength * (1 + burst * 0.8)).toFixed(2)}deg)` : "" });
    dress("persona", { transform: strength ? `skewX(${sway.toFixed(2)}deg)` : "", transformOrigin: strength ? "50% 100%" : "" });
    return strength > 0;
  };
}
