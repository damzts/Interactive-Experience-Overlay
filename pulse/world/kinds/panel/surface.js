// The strip, a row of bars that are like the surface of water. Whatever touches it is seen to travel to both ends. Rain dots it, the
// wind drives waves over it, and while nothing touches it, it is a row of dots.
import { air, animate, offer } from "../../kit.js";

const N = 56, APART = 2, HIGH = 14, STEP = 1 / 120;
/** How fast a wave goes, how hard it is pulled back, and how soon it is over. */
const SPEED = 1500, PULL = 60, DRAG = 3.2;
/** How hard the wind pushes, how many drops fall in a second, and how hard one is. */
const BLOWS = 420, DROPS = 9, DROP = 60;
/** How much more than a line it gives way. */
const SOFT = 2.2;

/** `name` is what a voice and a message call it. @param {HTMLElement} el @param {Record<string, any>} props */
export default function surface(el, { name }) {
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="0 0 ${N * APART} ${HIGH}" preserveAspectRatio="none"><path/></svg>`;
  const path = /** @type {Element} */ (el.querySelector("path"));
  const y = new Float64Array(N), v = new Float64Array(N);
  const touch = (/** @type {number} */ x, /** @type {number} */ force) => {
    const c = Math.min(N - 1, Math.max(0, Math.round(x)));
    for (let i = -2; i <= 2; i++) if (c + i >= 0 && c + i < N) v[c + i] += (SOFT * force) / (1 + Math.abs(i));
  };
  // A voice comes in the middle, because it touches a place a little before its end.
  offer(el, name, { at: (x) => [x, 0], ends: () => [0, N / 2 + 4], touch });

  animate(el, (dt, now) => {
    const wind = air("wind"), wet = air("wet");
    if (Math.random() < wet * DROPS * dt) touch(Math.random() * N, DROP);
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) {
      const h = Math.min(STEP, left);
      for (let i = 0; i < N; i++) {
        const pull = SPEED * ((y[i - 1] ?? y[i]) + (y[i + 1] ?? y[i]) - 2 * y[i]);
        v[i] += h * (pull - PULL * y[i] - DRAG * v[i] + wind * BLOWS * Math.sin(i / 5 + now / 260));
      }
      for (let i = 0; i < N; i++) {
        y[i] += h * v[i];
        busy ||= Math.abs(y[i]) > 0.02 || Math.abs(v[i]) > 0.3;
      }
    }
    if (!busy) [y, v].forEach((all) => all.fill(0));
    path.setAttribute("d", Array.from(y, (high, i) => {
      const half = Math.min(HIGH / 2 - 0.6, Math.abs(high)) + 0.01;
      return `M${(i + 0.5) * APART} ${(HIGH / 2 - half).toFixed(2)}v${(2 * half).toFixed(2)}`;
    }).join(""));
    return busy || wind > 0 || wet > 0;
  });
}
