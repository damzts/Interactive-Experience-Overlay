// @ts-check
// A telephone line from one side of the box to the other, a string under tension: whatever touches it is seen to travel. Lengths are in --u,
// from the top left corner of the box.
import { air, animate, offer } from "../../kit.js";

const N = 96, LEFT = 0, TENSION = 85 * 85, SMOOTH = 26, DRAG = 2.6, STEP = 1 / 120;
/** Seats are this far apart, about the length of a bird. */
const SEAT = 4.7, FIRST = 4;
/** How high its ends are, and how much of its length it hangs down in the middle. */
const TOP = 5.4, HANGS = 0.05;
/** How hard the wind pulls at it. How far apart the drops are in the wet, how far one falls, and how long it takes. */
const BLOWS = 60, APART = 11, FALLS = 20, FALLS_S = 1.8;

/** How long one --u is in this box, in pixels. @param {HTMLElement} box */
export const unit = (box) => parseFloat(getComputedStyle(box).fontSize) / 2.6;

/** `name` is what others call it. @param {HTMLElement} el @param {Record<string, any>} props */
export default function line(el, { name }) {
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="0 0 100 100" fill="none" stroke-linecap="round">
    <path stroke="var(--under)" stroke-width="0.7" opacity="0.6"/><path stroke="var(--wire)" stroke-width="0.24" opacity="0.6"/>
    <path stroke="var(--under)" stroke-width="1.15" opacity="0.8"/><path stroke="var(--wire)" stroke-width="0.46"/><path fill="var(--wire)" stroke="var(--under)" stroke-width="0.16"/></svg>`;
  const [thinUnder, thin, under, wire, wet] = el.querySelectorAll("path");
  const y = new Float64Array(N), v = new Float64Array(N), load = new Float64Array(N);
  /** Who is on it, where, and how heavy. @type {Map<HTMLElement, { x: number, weight: number }>} */
  const held = new Map();
  /** The drops on it and under it. `t` goes from 0 to 1, and in the first half one grows. */
  const drops = Array.from({ length: 24 }, () => ({ x: 0, y: 0, t: Math.random() }));
  let right = 100, wetness = 0;

  const node = (/** @type {number} */ x) => Math.min(N - 2, Math.max(1, ((x - LEFT) / (right - LEFT)) * (N - 1)));
  /** Where it hangs with nothing on it. Its ends are held. @param {number} x */
  const still = (x) => {
    const p = (x - LEFT) / (right - LEFT);
    return TOP + 4 * HANGS * right * p * (1 - p);
  };
  function measure() {
    const box = /** @type {HTMLElement | null} */ (el.closest(".component"));
    if (box?.clientWidth) right = box.clientWidth / unit(box);
  }

  /** @param {number} h */
  function swing(h) {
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

  /** @param {number} x @returns {[number, number]} */
  function at(x) {
    const i = node(x), a = Math.floor(i);
    return [x, still(x) + y[a] + (y[a + 1] - y[a]) * (i - a)];
  }

  /** The wetter it is, the more drops. @param {number} dt @param {number} much */
  function drip(dt, much) {
    let all = "";
    for (const drop of drops.slice(0, (much * (right - LEFT)) / APART)) {
      drop.t += dt / FALLS_S;
      if (drop.t > 1 || !drop.x) Object.assign(drop, { t: drop.t % 1, x: 2 + Math.random() * (right - 4), y: 0 });
      if (drop.t < 0.5 || !drop.y) drop.y = at(drop.x)[1];
      const fall = Math.max(0, 2 * drop.t - 1) ** 2, r = 0.7 * Math.min(1, 3 * much, 3 * drop.t) * (1 - fall);
      if (r > 0.2) all += `M${drop.x.toFixed(2)} ${(drop.y + fall * FALLS).toFixed(2)}c${[r, 1.4 * r, r, 2.4 * r, 0, 2.4 * r, -r, 0, -r, -r, 0, -2.4 * r].map((n) => n.toFixed(2)).join(" ")}Z`;
    }
    wet.setAttribute("d", all);
  }

  measure();
  offer(el, name, {
    at,
    ends: () => [2, right / 2 + 4],
    seat(who, flock) {
      const taken = [...held].filter(([other]) => other !== who).map(([, spot]) => spot.x);
      let x = FIRST + Math.random() * (right - 2 * FIRST);
      const seats = [];
      for (let s = FIRST; s < right - FIRST; s += SEAT) if (taken.every((t) => Math.abs(t - s) > SEAT * 0.8)) seats.push(s);
      if (seats.length) x = seats[Math.floor(Math.random() * seats.length)] + Math.random() - 0.5;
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
    touch(x, force) {
      const c = Math.round(node(x));
      for (let i = -2; i <= 2; i++) if (c + i > 0 && c + i < N - 1) v[c + i] += force / (1 + Math.abs(i));
    },
  });
  animate(el, (dt, now) => {
    measure();
    const wind = air("wind") * (0.6 + 0.4 * Math.sin(now / 610));
    for (let i = 0; i < N; i++) load[i] = wind * BLOWS * Math.sin(i / 6 + now / 190);
    for (const [who, { x, weight }] of held) {
      if (!who.isConnected) {
        held.delete(who);
        continue;
      }
      const i = node(x), a = Math.floor(i);
      load[a] += weight * (1 - i + a);
      load[a + 1] += weight * (i - a);
    }
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) busy = swing(Math.min(STEP, left));
    draw();
    const much = air("wet");
    if (much || wetness) drip(dt, much);
    wetness = much;
    return busy || wind > 0 || much > 0;
  });
}
