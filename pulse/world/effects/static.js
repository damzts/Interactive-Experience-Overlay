// A bad connection: the line jags, and text and pictures tear whenever something happens. In between it is still.
import { dress, place, width } from "../kit.js";

export const SKY = "repeating-linear-gradient(#000a 0 0.35vh, #0000 0.35vh 0.9vh), linear-gradient(#1a0f2ef2, #1a0f2ea0)";
const BARS = 16, AFTER = 7;
const TEXTS = ["chat", "board", "desk", "caption"];
/** What is large changes less than three times a second, because faster flashes can harm viewers. */
const SLOW_MS = 350, LINE_MS = 140;

/** The same number from 0 to 1 for the same `n`. @param {number} n */
const pick = (n) => Math.abs(Math.sin(n * 12.9) * 43758.5) % 1;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function noise(el) {
  const colours = ["var(--accent)", "var(--spark)", "#fff"];
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100">${Array.from({ length: BARS }, (_, i) => `<rect fill="${colours[i % 3]}"/>`).join("")}</svg>`);
  const bars = [...el.querySelectorAll("rect")];
  let tears = 0, beat = 0;
  place("line")?.bend(el, (x) => tears * Math.sin(x * 7.3 + beat * 5.1) * Math.sin(x * 1.7 + beat) * 0.9);

  return ({ strength, front, burst, dt, now }) => {
    tears = burst * strength;
    beat = Math.floor(now / LINE_MS);
    if (front !== null) place("line")?.touch(front, 300 * dt);
    const slow = Math.floor(now / SLOW_MS);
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

    const off = 0.05 * strength + 0.13 * tears;
    const textShadow = strength ? `${off.toFixed(3)}em 0 #ff2fb9b0, ${(-off).toFixed(3)}em 0 #35f0ffb0, var(--shade)` : "";
    for (const area of TEXTS) dress(area, { textShadow });
    dress("persona", { filter: tears ? `drop-shadow(${tears}vh 0 #ff2fb980) drop-shadow(${-tears}vh 0 #35f0ff80)` : "" });
    return front !== null || tears > 0;
  };
}
