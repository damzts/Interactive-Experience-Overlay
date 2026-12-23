// The telephone line over the top of the picture, a string under tension: whatever touches it is seen to travel.
import { animate, offer, place, width } from "../kit.js";

const N = 96, LEFT = -4, TENSION = 85 * 85, SMOOTH = 26, DRAG = 2.6, STEP = 1 / 120;
/** Seats are this far apart, about the length of a bird. The first ones are clear of what the page shows on the right. */
const SEAT = 4.7, FIRST = 9, NEAR = 0.38;

/** @param {HTMLElement} el */
export default function line(el) {
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="0 0 100 100" fill="none" stroke-linecap="round">
    <path stroke="var(--under)" stroke-width="0.7" opacity="0.6"/><path stroke="var(--wire)" stroke-width="0.24" opacity="0.6"/>
    <path stroke="var(--under)" stroke-width="1.15" opacity="0.8"/><path stroke="var(--wire)" stroke-width="0.46"/></svg>`;
  const [thinUnder, thin, under, wire] = el.querySelectorAll("path");
  const y = new Float64Array(N), v = new Float64Array(N), load = new Float64Array(N);
  /** Who is on it, where, and how heavy. @type {Map<HTMLElement, { x: number, weight: number }>} */
  const held = new Map();
  /** Who bends it, and how. @type {Map<HTMLElement, (x: number) => number>} */
  const bends = new Map();
  let right = 0, end = 0;

  const node = (/** @type {number} */ x) => Math.min(N - 2, Math.max(1, ((x - LEFT) / (right - LEFT)) * (N - 1)));
  /** Where it hangs with nothing on it. Its ends are held. @param {number} x */
  const still = (x) => {
    const p = (x - LEFT) / (right - LEFT);
    let low = 5.4 + (end - 5.4) * p + 13.5 * p * (1 - p);
    for (const shape of bends.values()) low += shape(x) * Math.min(1, 12 * p * (1 - p));
    return low;
  };
  /** Without a pole it goes on out of the picture. */
  const measure = () => ([right, end] = place("pole")?.at(0) ?? [width() + 4, 5.4]);

  function swing(/** @type {number} */ h) {
    let busy = false;
    for (let i = 1; i < N - 1; i++) {
      const pull = TENSION * (y[i - 1] - 2 * y[i] + y[i + 1]) + SMOOTH * (v[i - 1] - 2 * v[i] + v[i + 1]) - DRAG * v[i] + load[i];
      v[i] += h * pull;
      busy ||= Math.abs(v[i]) > 0.05 || Math.abs(pull) > 0.2;
    }
    for (let i = 1; i < N - 1; i++) y[i] += h * v[i];
    return busy;
  }

  function draw() {
    let low = "", high = "";
    for (let i = 0; i < N; i++) {
      const x = LEFT + (i * (right - LEFT)) / (N - 1), go = `${i ? "L" : "M"}${x.toFixed(2)} `;
      low += go + (still(x) + y[i]).toFixed(2);
      high += go + (still(x) * 0.62 - 0.9 + y[i] * 0.4).toFixed(2);
    }
    for (const path of [under, wire]) path.setAttribute("d", low);
    for (const path of [thinUnder, thin]) path.setAttribute("d", high);
  }

  measure();
  offer(el, "line", {
    at(x) {
      const i = node(x), a = Math.floor(i);
      return [x, still(x) + y[a] + (y[a + 1] - y[a]) * (i - a)];
    },
    ends: () => [2, Math.min(right, width()) - 2.5],
    seat(who, flock) {
      const taken = [...held].filter(([other]) => other !== who).map(([, spot]) => spot.x);
      let x = FIRST + Math.random() * (right - 2 * FIRST);
      for (const to of [right * NEAR, right - FIRST]) {
        const free = [];
        for (let s = FIRST; s < to; s += SEAT) if (taken.every((t) => Math.abs(t - s) > SEAT * 0.8)) free.push(s);
        if (!free.length) continue;
        x = free[Math.floor(Math.random() * free.length)] + Math.random() - 0.5;
        break;
      }
      if (flock && taken.some((t) => Math.abs(t - x) < SEAT * 0.8)) {
        // A flock sits closer, and leaves the rest of the room to messages.
        const free = [];
        for (let s = FIRST; s < right - FIRST; s += SEAT / 4) if (taken.every((t) => Math.abs(t - s) > SEAT * 0.4)) free.push(s);
        if (!free.length) return null;
        x = free[Math.floor(Math.random() * free.length)];
      }
      held.set(who, { x, weight: 0 });
      return x;
    },
    hold: (who, x, weight) => void held.set(who, { x, weight }),
    free: (who) => void held.delete(who),
    bend: (who, shape) => void bends.set(who, shape),
    touch(x, force) {
      const c = Math.round(node(x));
      for (let i = -2; i <= 2; i++) if (c + i > 0 && c + i < N - 1) v[c + i] += force / (1 + Math.abs(i));
    },
  });
  animate(el, (dt) => {
    measure();
    load.fill(0);
    for (const [who, { x, weight }] of held) {
      if (!who.isConnected) {
        held.delete(who);
        continue;
      }
      const i = node(x), a = Math.floor(i);
      load[a] += weight * (1 - i + a);
      load[a + 1] += weight * (i - a);
    }
    for (const who of bends.keys()) if (!who.isConnected) bends.delete(who);
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) busy = swing(Math.min(STEP, left));
    draw();
    return busy;
  });
}
