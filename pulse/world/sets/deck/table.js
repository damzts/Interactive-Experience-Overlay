// What the cards stand on, which is not seen. A voice, rain and wind touch it, and that goes through the hand as a wave.
import { air, animate, offer } from "../../kit.js";

const N = 24, STEP = 1 / 120;
/** How fast a wave goes, how hard it is pulled back, and how soon it is over. */
const SPEED = 420, PULL = 70, DRAG = 4;
/** How hard the wind pushes, how many drops fall in a second, and how hard one is. */
const BLOWS = 34, DROPS = 5, DROP = 14;
/** How much of a touch gets through, and how far a card goes at most. */
const SOFT = 0.2, FAR = 1;

/** `name` is what a voice calls it, because each component of the set has its own. @param {HTMLElement} el @param {Record<string, any>} props */
export default function table(el, { name }) {
  if ("wave" in el.dataset) return;
  el.dataset.wave = "";
  const y = new Float64Array(N), v = new Float64Array(N);
  const touch = (/** @type {number} */ x, /** @type {number} */ force) => {
    const c = Math.min(N - 1, Math.max(0, Math.round(x)));
    for (let i = -1; i <= 1; i++) if (c + i >= 0 && c + i < N) v[c + i] += (SOFT * force) / (1 + Math.abs(i));
  };
  // A voice touches a place a little before its end, and that is the second card.
  offer(el, name, { at: (x) => [x, 0], ends: () => [0, 5], touch });

  animate(el, (dt, now) => {
    const wind = air("wind"), wet = air("wet");
    if (Math.random() < wet * DROPS * dt) touch(Math.random() * 12, DROP / SOFT);
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) {
      const h = Math.min(STEP, left);
      for (let i = 0; i < N; i++) {
        const pull = SPEED * ((y[i - 1] ?? y[i]) + (y[i + 1] ?? y[i]) - 2 * y[i]);
        v[i] += h * (pull - PULL * y[i] - DRAG * v[i] + wind * BLOWS * Math.sin(i / 1.5 + now / 300));
      }
      for (let i = 0; i < N; i++) {
        y[i] += h * v[i];
        busy ||= Math.abs(y[i]) > 0.01 || Math.abs(v[i]) > 0.1;
      }
    }
    if (!busy) [y, v].forEach((all) => all.fill(0));
    for (const one of /** @type {Iterable<HTMLElement>} */ (el.parentElement?.querySelectorAll("[data-place]") ?? [])) {
      one.style.setProperty("--wave", Math.max(-FAR, Math.min(FAR, y[Number(one.dataset.place) % N])).toFixed(3));
    }
    return busy || wind > 0 || wet > 0;
  });
}
