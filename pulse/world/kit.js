// @ts-check
// What every file in kinds/ may use: one clock for all that moves, places that are known by name, and what is in the air. An effect
// uses only the width of the picture.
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
/** @type {Map<HTMLElement, { step: Step, end?: () => void }>} */
const steps = new Map();
let frame = 0;
let last = 0;
let changes = 0;

/** Calls `step` for each frame while anything moves, and once after each change on the stage. When the element is gone it
 * calls `end`, and nothing more. @param {HTMLElement} el @param {Step} step @param {() => void} [end] */
export function animate(el, step, end) {
  steps.set(el, { step, end });
  wake();
}

/** How often something has happened on the stage while this page was open. */
export const happened = () => changes;

/** A signal changed the stage. */
export function stir() {
  changes++;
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
  for (const [el, { step, end }] of steps) {
    try {
      if (el.isConnected) {
        moving = step(dt, now) || moving;
      } else {
        steps.delete(el);
        end?.();
      }
    } catch (e) {
      steps.delete(el);
      report(`cannot move ${el.dataset.kind} ${el.dataset.id}: ${e}`);
    }
  }
  frame = moving ? requestAnimationFrame(tick) : 0;
}

/** The voice that is heard now. `from` is where on the line it comes from, since `at` in milliseconds, or null while nobody talks.
 * `sounds` is true once this page has played a clip, and `loud` says how loud the last one is, from 0 to 1, or null after its end.
 * @type {{ from: number | null, at: number, sounds: boolean, loud: (() => number | null) | null }} */
export const voice = { from: null, at: 0, sounds: false, loud: null };

/** What each effect that is on does to the air, and how strong it is. @type {Map<HTMLElement, { does: Record<string, number>, strength: number }>} */
const effects = new Map();
/** @type {Record<string, number>} */
let felt = {};

/** How much of something is in the air now, from 0 to 1, such as "wet" or "wind". It does not tell who brings it. A stylesheet reads the
 * same as `var(--air-wind, 0)`. @param {string} what */
export const air = (what) => felt[what] ?? 0;

/** The effect in `el` does this to the air. Of several the strongest counts. True if that changed something, so that whoever drew before
 * it in this frame draws again. @param {HTMLElement} el @param {Record<string, number>} does @param {number} strength */
export function setAir(el, does, strength) {
  if (strength) effects.set(el, { does, strength });
  else effects.delete(el);
  /** @type {Record<string, number>} */
  const now = {};
  for (const one of effects.values()) {
    for (const [what, most] of Object.entries(one.does)) now[what] = Math.min(1, Math.max(now[what] ?? 0, most * one.strength || 0));
  }
  const changed = Object.keys({ ...felt, ...now }).filter((what) => felt[what] !== now[what]);
  felt = now;
  for (const what of changed) document.documentElement.style.setProperty(`--air-${what}`, what in now ? now[what].toFixed(3) : "");
  return changed.length > 0;
}

/** Something to sit on or hang from. `along` is a spot on it, and every place has its own way to measure that.
 * @typedef {object} Place
 * @property {(along: number) => [number, number]} at Where the spot is now.
 * @property {() => [number, number]} ends Between which spots something may hang.
 * @property {(who: HTMLElement, flock?: boolean) => number | null} seat Finds a free spot and keeps it for `who`, as long as that is there.
 * @property {(who: HTMLElement, along: number, weight: number) => void} hold `who` is at the spot, and weighs on it.
 * @property {(who: HTMLElement) => void} free `who` has left.
 * @property {(along: number, force: number) => void} touch Something strikes it there. Down is more than 0.
 */
/** @type {Map<string, { el: HTMLElement, place: Place }>} */
const places = new Map();
const plain = { ends: () => /** @type {[number, number]} */ ([0, width()]), seat: () => 0, hold() {}, free() {}, touch() {} };

/** Makes `el` a place that others find by `name`. What it leaves out does nothing.
 * @param {HTMLElement} el @param {string} name @param {Pick<Place, "at"> & Partial<Place>} place */
export const offer = (el, name, place) => void places.set(name, { el, place: { ...plain, ...place } });

/** The place with this name, or nothing if it is not on this page now, or on its way out. @param {string} name @returns {Place | undefined} */
export function place(name) {
  const found = places.get(name);
  return found?.el.isConnected && !("leaving" in found.el.dataset) ? found.place : undefined;
}
