// @ts-check
// The water. Whatever touches it goes both ways as a wave. The wind drives it, rain and messages fall into it, a raid crosses it as a
// swell, and a voice makes it tremble. When it is at rest, no frame is drawn.
import { air, animate, offer } from "../../kit.js";
import { carry } from "./float.js";

/** Lengths are in --u. How deep it is, the least and the most that waves leave of that, and how far apart its points are. */
const DEPTH = 6, LOW = 3.6, TOP = 14, APART = 1.5, STEP = 1 / 120;
/** How hard its neighbours pull a point, how hard it is pulled back, and how soon a wave is over. */
const SPEED = 260, PULL = 5, DRAG = 1.5;
/** How hard a message strikes it, how hard rain does, how many drops of rain fall in a second, and how much of a voice it feels. */
const MESSAGE = 17, RAIN = 5, DROPS = 14, VOICE = 0.45, BLOWS = 13;
/** A drop falls from so high above the water, so fast. Of many messages at once only some are seen. */
const HIGH = 15, FALLS = 70, MOST = 5;
/** How long a swell takes to cross, and how wide it is. */
const CROSSES_S = 5, WIDE = 15;

/** As long as the transition in the stylesheet. */
export const LEAVE_MS = 500;

/** `name` is what a voice calls it. @typedef {{ name: string, messages: number, swell?: { of: string, viewers: number } }} Props */
/** @type {WeakMap<HTMLElement, (props: Props) => void>} */
const waters = new WeakMap();

/** How high the swell of a raid is. Ten times as many are one step more. @param {number} viewers */
export const swells = (viewers) => Math.min(6, 2 + 1.5 * Math.log10(Math.max(1, viewers)));

/** @param {HTMLElement} el @param {Props} props */
export default function water(el, props) {
  if (!waters.has(el)) waters.set(el, fill(el, props.name));
  waters.get(el)?.(props);
}

/** @param {HTMLElement} el @param {string} name */
function fill(el, name) {
  el.innerHTML = '<svg><defs><linearGradient id="tide-mass" x2="0" y2="1"><stop/><stop offset="0.6"/></linearGradient></defs><path class="under"/><path class="mass"/><path class="top"/></svg>';
  const [under, mass, top] = el.querySelectorAll("path");
  let y = new Float64Array(2), v = new Float64Array(2);
  /** `r` is its size. One that `strikes` nothing is only seen. @type {{ x: number, y: number, v: number, sideways: number, r: number, strikes: number }[]} */
  let drops = [];
  /** @type {{ at: number, high: number }[]} */
  let swell = [];
  let heard = NaN, last = "", turn = 0, waits = 0;

  const touch = (/** @type {number} */ x, /** @type {number} */ force) => {
    const c = Math.round(x);
    for (let i = -2; i <= 2; i++) if (y[c + i] !== undefined) v[c + i] += force / (1 + Math.abs(i));
  };
  offer(el, name, { at: (x) => [x * APART, 0], ends: () => [0, y.length * 0.8 + 4], touch: (x, force) => touch(x, -VOICE * force) });
  /** Along the width, but never two near each other. */
  const somewhere = () => ((turn++ * 0.618034 + 0.31) % 1) * (y.length - 1) * APART;
  /** How high it is at `x`. */
  const level = (/** @type {number} */ x) => {
    const at = Math.min(y.length - 1, Math.max(0, x / APART)), i = Math.floor(at), part = at - i;
    const all = DEPTH + y[i] * (1 - part) + (y[i + 1] ?? y[i]) * part + swell.reduce((sum, one) => sum + one.high * Math.exp(-(((x - one.at) / WIDE) ** 2)), 0);
    return Math.min(TOP, Math.max(LOW, all));
  };

  /** The waves go on by `dt` seconds. True while there are any. @param {number} dt @param {number} now @param {number} wind */
  function wave(dt, now, wind) {
    let busy = false;
    for (let left = dt || STEP; left > 0; left -= STEP) {
      const h = Math.min(STEP, left);
      for (let i = 0; i < y.length; i++) {
        const pull = SPEED * ((y[i - 1] ?? y[i]) + (y[i + 1] ?? y[i]) - 2 * y[i]);
        v[i] += h * (pull - PULL * y[i] - DRAG * v[i] + wind * BLOWS * Math.sin(i / 4.5 + now / 420));
      }
      for (let i = 0; i < y.length; i++) {
        y[i] += h * v[i];
        busy ||= Math.abs(y[i]) > 0.03 || Math.abs(v[i]) > 0.15;
      }
    }
    if (!busy) [y, v].forEach((all) => all.fill(0));
    return busy;
  }

  /** @param {number} dt @param {number} wet */
  function fall(dt, wet) {
    waits += wet * DROPS * dt;
    for (; waits >= 1; waits--) drops.push({ x: Math.random() * (y.length - 1) * APART, y: DEPTH + HIGH, v: -30, sideways: 0, r: 0.22, strikes: RAIN });
    /** @type {typeof drops} */
    const splashes = [];
    drops = drops.filter((one) => {
      one.v -= FALLS * dt;
      one.y += one.v * dt;
      one.x += one.sideways * dt;
      if (one.y > level(one.x) || (!one.strikes && one.v > 0)) return true;
      if (one.strikes) touch(one.x / APART, -one.strikes);
      if (one.strikes === MESSAGE) for (const side of [-7, 1.5, 8]) splashes.push({ x: one.x, y: level(one.x), v: 24 - Math.abs(side), sideways: side, r: 0.28, strikes: 0 });
      return false;
    });
    drops.push(...splashes);
  }

  animate(el, (dt, now) => {
    const box = /** @type {HTMLElement} */ (el.parentElement);
    const u = parseFloat(getComputedStyle(box).fontSize) / 2.6, wide = box.clientWidth / u, high = box.clientHeight / u;
    if (!(wide > 0)) return false;
    const points = Math.ceil(wide / APART) + 1;
    if (points !== y.length) [y, v] = [new Float64Array(points), new Float64Array(points)];
    const wind = air("wind"), wet = air("wet");
    for (const one of swell) one.at += ((wide + 4 * WIDE) / CROSSES_S) * dt;
    swell = swell.filter(({ at }) => at < wide + 2 * WIDE);
    fall(dt, wet);
    const waves = wave(dt, now, wind);
    const carries = carry(box, u, (x) => level(x / u) * u, dt);

    const line = Array.from(y, (_, i) => `${i ? "L" : "M"}${(i * APART).toFixed(1)} ${(high - level(i * APART)).toFixed(2)}`).join("");
    const down = `V${high + 1}H-1Z`;
    // The back is the same water a little further away, so it does the same a little later.
    const far = Array.from(y, (_, i) => `${i ? "L" : "M"}${(i * APART).toFixed(1)} ${(high - 0.9 - DEPTH - 0.6 * (level(i * APART - 7) - DEPTH)).toFixed(2)}`).join("");
    for (const svg of box.querySelectorAll(":scope > .back svg, :scope > .water svg")) svg.setAttribute("viewBox", `0 0 ${wide} ${high}`);
    const [behind, falling] = box.querySelectorAll(":scope > .back path");
    behind?.setAttribute("d", far + down);
    mass.setAttribute("d", line + down);
    for (const one of [under, top]) one.setAttribute("d", line);
    falling?.setAttribute("d", drops.map(({ x, y: at, v: speed, r }) => {
      // The faster, the longer.
      const tail = r * (1 + Math.abs(speed) / 14);
      return `M${(x - r).toFixed(2)} ${(high - at).toFixed(2)}a${r} ${r} 0 0 0 ${2 * r} 0L${x.toFixed(2)} ${(high - at - tail).toFixed(2)}Z`;
    }).join(""));
    return waves || carries || drops.length > 0 || swell.length > 0 || wind > 0 || wet > 0;
  });

  return (/** @type {Props} */ { messages, swell: next }) => {
    for (let i = 0; i < Math.min(MOST, messages - heard); i++) drops.push({ x: somewhere(), y: DEPTH + HIGH + 2 * i, v: 0, sideways: 0, r: 0.62, strikes: MESSAGE });
    heard = messages;
    if (next && next.of !== last) swell.push(...[0, 1].map((i) => ({ at: -WIDE * (1.5 + 2.4 * i), high: swells(next.viewers) * (1 - 0.35 * i) })));
    last = next?.of ?? "";
  };
}
