// It rains from the top of the picture, the line drips, and whoever is on screen gets wet.
import { air, dress, place, width } from "../kit.js";

export const SKY = "linear-gradient(#1b2b45f2, #24395acc 50%, #24395a66)";
const DROPS = 150, FALLING = 110, DRIPS = 9;

/** @param {HTMLElement} el @returns {import("../kinds/effect.js").Draw} */
export default function rain(el) {
  el.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 100 100" fill="none" stroke-linecap="round">
    <defs><linearGradient id="fall" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="0" y2="42"><stop offset="0.45" stop-color="#d6e6ff"/><stop offset="1" stop-color="#d6e6ff" stop-opacity="0"/></linearGradient></defs>
    <path stroke="url(#fall)" stroke-width="0.46"/><path stroke="#dbe9ff" stroke-width="0.6" opacity="0.8"/>
    ${'<ellipse fill="#d6e6ff" stroke="#1b2b45" stroke-width="0.12"/>'.repeat(DRIPS)}</svg>`);
  const [falling, crossing] = el.querySelectorAll("path");
  const fade = /** @type {Element} */ (el.querySelector("linearGradient"));
  const wide = () => width() + 17;
  const drops = Array.from({ length: DROPS }, () => ({ x: Math.random(), y: Math.random() * 100, fast: 0.8 + Math.random() * 0.45 }));
  const drips = [...el.querySelectorAll("ellipse")].map((drip) => ({ drip, x: Math.random(), t: Math.random() }));

  return ({ strength, low, front, burst, dt }) => {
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

    const line = place("line");
    if (front !== null) line?.touch(front, 300 * dt);
    for (const one of drips) {
      one.t += dt * (0.55 + burst);
      if (one.t > 1) Object.assign(one, { t: 0, x: Math.random() });
      const grow = Math.min(1, one.t / 0.45), fall = Math.max(0, (one.t - 0.45) / 0.55);
      const [x, y] = line?.at(3 + one.x * (width() - 20)) ?? [0, -9];
      const spot = { cx: x, cy: y + 0.5 + fall * fall * 22, rx: 0.6 * grow, ry: (0.7 + fall * 0.6) * grow, opacity: strength * (1 - fall * fall) };
      for (const [name, value] of Object.entries(spot)) one.drip.setAttribute(name, value.toFixed(3));
    }

    air.rain = strength;
    dress("persona", { filter: strength ? `brightness(${1 - 0.22 * strength}) saturate(${1 - 0.15 * strength}) drop-shadow(0 0 ${0.35 * strength}vh #9cc4ff)` : "" });
    return strength > 0;
  };
}
