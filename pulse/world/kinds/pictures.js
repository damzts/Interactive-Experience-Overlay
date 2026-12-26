// @ts-check
// An effect made of the owner's pictures, for which nobody has to write a file. Some of them fall, rise or cross: a burst in a short
// effect, a gentle stream in a long one. What is near is bigger, faster and in front.
import { air, report, wake, width } from "../kit.js";
import { address } from "./image.js";

/** What the hub says of one. @typedef {{ pictures: string[], moves: "falls" | "rises" | "crosses", seconds: number, long: boolean }} Pictures */
/** One on its way. `at` is its lane from 0 to 1, `near` how near it is, `r` how far it reaches from its middle, `k` how much of its way
 * is done, `s` how many seconds that takes, `swing` an angle that goes on, and `blown` how far the wind has carried it.
 * @typedef {{ img: HTMLImageElement, at: number, near: number, r: number, k: number, s: number, swing: number, sway: number, tilt: number, blown: number }} One */

/** How many come without a size, at least when one more cause comes, and at once. Each is a layer that OBS puts together. */
const PLAIN = 14, FEW = 3, MOST = 40;
/** The side of a square as big as the picture, whatever its shape. A small file is not enlarged by more than this. */
const SMALL = 8, BIG = 19, ENLARGED = 2.5;
/** How long the way of the slowest is, in a burst and in a stream. */
const BURST_S = 6.5, STREAM_S = 12;
/** How far a full wind carries one in a second. */
const WIND = 11;
/** From one lane to the next, so that they are spread out, and still in no order. */
const LANE = 0.618034;

/** @param {number} from @param {number} to @param {number} k */
const mix = (from, to, k) => from + (to - from) * k;
/** @param {number} from @param {number} to */
const some = (from, to) => mix(from, to, Math.random());

/** Where the middle of one is, and its turn in degrees. @type {Record<string, (one: One) => [number, number, number]>} */
const WAYS = {
  // Like a leaf: it hangs from a point that sinks, and swings.
  falls: ({ at, r, k, swing, sway, tilt }) => [at * width() + sway * Math.sin(swing), mix(-r, 100 + r, k) - sway * 0.4 * Math.sin(swing) ** 2, tilt - 3 * sway * Math.sin(swing)],
  // Like a balloon: it hardly turns, and is faster the higher it is.
  rises: ({ at, r, k, swing, sway, tilt }) => [at * width() + sway * 0.6 * Math.sin(swing), mix(100 + r, -r, k ** 1.3), tilt / 2 + sway * Math.cos(swing)],
  // From the right, as every effect comes. It rides on waves and leans into them.
  crosses: ({ at, r, k, swing, sway, tilt }) => [mix(width() + r, -r, k), mix(10, 90, at) + sway * 0.7 * Math.sin(swing), tilt / 2 - 2 * sway * Math.cos(swing)],
};

/** How many come for a cause of this size. As dense on a narrow picture as on a wide one. @param {number | null} size */
const many = (size) => Math.ceil(Math.min(MOST, size === null ? PLAIN : 3 + 5 * Math.sqrt(Math.max(1, size))) * Math.min(1, width() / 178));

/** @param {Pictures} own @returns {(el: HTMLElement) => import("./effect.js").Draw} */
export default ({ pictures: files, moves, seconds, long }) => (el) => {
  const lasts = long ? STREAM_S : Math.min(BURST_S, seconds * 0.75);
  /** Those that are ready to be shown. @type {HTMLImageElement[]} */
  const ready = [];
  for (const file of files) {
    const img = document.createElement("img");
    img.src = address(file);
    img.decode().then(() => { ready.push(img); wake(); }, () => report(`no picture ${file} in the folder media`));
  }
  /** @type {Set<One>} */
  const flying = new Set();
  /** When the next ones come, the first of them first. @type {number[]} */
  let next = [];
  let t = 0, came = 0, wanted = 0, last = /** @type {number | null | undefined} */ (undefined);
  const first = Math.random();

  function launch() {
    if (flying.size >= MOST) return;
    const near = Math.random(), at = (first + came++ * LANE + some(0, 0.12)) % 1;
    // Each of the pictures in turn would be a pattern, and the same one twice looks like a mistake.
    if (ready.length > 1) ready.push(...ready.splice(Math.floor(Math.random() * (ready.length - 1)), 1));
    const from = ready[ready.length - 1], img = /** @type {HTMLImageElement} */ (from.cloneNode());
    const shape = Math.sqrt(from.naturalWidth / from.naturalHeight), own = (100 * from.naturalHeight * shape) / innerHeight;
    const side = Math.min(mix(SMALL, BIG, near ** 1.6), ENLARGED * own), [w, h] = [side * shape, side / shape];
    const u = (/** @type {number} */ x) => `calc(${x.toFixed(2)} * var(--u))`;
    Object.assign(img.style, { position: "absolute", left: u(-w / 2), top: u(-h / 2), width: u(w), height: u(h), zIndex: String(Math.round(near * 9)), willChange: "transform, opacity" });
    el.append(img);
    const s = lasts * mix(1, 0.68, near) * some(0.92, 1);
    // In a wind it sets off from further right, so that none of the picture stays empty.
    const blown = moves === "crosses" ? 0 : (air("wind") * WIND * s) / 2;
    flying.add({ img, at, near, r: Math.hypot(w, h) / 2 + 3, k: 0, s, swing: some(0, 6.28), sway: some(2, 5), tilt: some(-14, 14), blown });
  }

  return ({ strength, size, dt }) => {
    if (!ready.length) return false;
    t += dt;
    if (long) {
      if (!next.length) next = [t + (came ? (lasts / (0.7 * many(size))) * some(0.6, 1.4) : 0)];
    } else if (size !== last) {
      // Most of them come at once, and the last in time to be through at the end.
      const more = Math.max(FEW, many(size) - wanted), over = Math.max(0.4, seconds - lasts - 0.3);
      next = [...next, ...Array.from({ length: more }, (_, i) => t + over * ((i + Math.random()) / more) ** 1.6)].sort((a, b) => a - b);
      [last, wanted] = [size, many(size)];
    }
    for (; next.length && next[0] <= t; next.shift()) launch();
    const px = innerHeight / 100, wind = air("wind") * WIND;
    for (const one of flying) {
      one.k += dt / one.s;
      one.swing += dt * mix(1.5, 2.3, one.near);
      one.blown -= dt * wind;
      const [x, y, turn] = WAYS[moves](one);
      one.img.style.transform = `translate(${((x + one.blown) * px).toFixed(1)}px, ${(y * px).toFixed(1)}px) rotate(${turn.toFixed(1)}deg)`;
      one.img.style.opacity = strength.toFixed(2);
      if (one.k < 1) continue;
      one.img.remove();
      flying.delete(one);
    }
    return strength > 0 && (long || flying.size > 0 || next.length > 0);
  };
};
