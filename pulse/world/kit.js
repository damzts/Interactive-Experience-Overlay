// @ts-check
// What every file in kinds/ may use: one clock for all that moves, and places that are known by name.
// Lengths are in hundredths of the canvas height, from the top left corner of the sky.

/** What went wrong so far. @type {Set<string>} */
const reported = new Set();

/** Says what went wrong, once. As an error, because OBS writes nothing less to its log. @param {string} what */
export function report(what) {
  if (reported.has(what)) return;
  reported.add(what);
  console.error(what);
}

export const width = () => (100 * innerWidth) / innerHeight;

/** Moves something on by `dt` seconds, at the time `now` in milliseconds. True while it goes on by itself.
 * @typedef {(dt: number, now: number) => boolean} Step */
/** @type {Map<HTMLElement, Step>} */
const steps = new Map();
let frame = 0;
let last = 0;

/** Calls `step` for each frame while anything moves, and once after each change on the stage. It ends with the
 * element. @param {HTMLElement} el @param {Step} step */
export function animate(el, step) {
  steps.set(el, step);
  wake();
}

/** Something happened. When nothing moves any more, no frame is drawn until the next call. */
export function wake() {
  if (frame || !steps.size) return;
  last = performance.now();
  frame = requestAnimationFrame(tick);
}

/** @param {number} now */
function tick(now) {
  const dt = Math.min(0.1, Math.max(0, now - last) / 1000);
  last = now;
  let moving = false;
  for (const [el, step] of steps) {
    if (!el.isConnected) {
      steps.delete(el);
      continue;
    }
    try {
      moving = step(dt, now) || moving;
    } catch (e) {
      steps.delete(el);
      report(`cannot move ${el.dataset.kind} ${el.dataset.id}: ${e}`);
    }
  }
  frame = moving ? requestAnimationFrame(tick) : 0;
}

/** Something to sit on or hang from. `along` is a spot on it, and every place has its own way to measure that.
 * @typedef {object} Place
 * @property {(along: number) => [number, number]} at Where the spot is now.
 * @property {(who: HTMLElement) => number} seat Finds a free spot and keeps it for `who`, as long as that is there.
 * @property {(who: HTMLElement, along: number, weight: number) => void} hold `who` is at the spot, and weighs on it.
 * @property {(who: HTMLElement) => void} free `who` has left.
 * @property {(along: number, force: number) => void} touch Something strikes it there. Down is more than 0. */
/** @type {Map<string, { el: HTMLElement, place: Place }>} */
const places = new Map();
const plain = { seat: () => 0, hold() {}, free() {}, touch() {} };

/** Makes `el` a place that others find by `name`. What it leaves out does nothing.
 * @param {HTMLElement} el @param {string} name @param {Pick<Place, "at"> & Partial<Place>} place */
export const offer = (el, name, place) => void places.set(name, { el, place: { ...plain, ...place } });

/** The place with this name, or nothing if it is not on this page now. @param {string} name @returns {Place | undefined} */
export function place(name) {
  const found = places.get(name);
  return found?.el.isConnected ? found.place : undefined;
}
