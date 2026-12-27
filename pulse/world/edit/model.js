// @ts-check
// What the editor changes, and how. Each change makes a new state and leaves the old one as it was, so that it can be undone.

/** @typedef {import("../layout.js").Listed & { shows: string[], lacks: string[] }} Listed */
/** @typedef {import("../layout.js").At} At */
/** @typedef {import("../layout.js").Placed} Placed */
/** @typedef {import("../layout.js").View} View */
/** @typedef {{ theme: string, views: View[] }} State */

const round = (/** @type {number} */ n) => Math.round(n * 100) / 100;
export const TEXT = { least: 0.2, most: 5 };

/** What the hub is told. What fills the canvas has no place. @param {State} state */
export const toEdit = ({ theme, views }) => ({ theme, views: views.map(({ name, canvas, sound, components }) => ({ name, canvas, sound,
  components: components.map(({ name, at, text }) => ({ name, at: at ? { x: round(at.x), y: round(at.y), width: round(at.width), height: round(at.height), ...(text !== 1 && { text }) } : {} })) })) });

/** @param {State} state @param {string} name @param {(view: View) => View} change @returns {State} */
export const inView = (state, name, change) => ({ ...state, views: state.views.map((view) => (view.name === name ? change(view) : view)) });
/** @param {View} view @param {string} name @param {Partial<Placed>} set @returns {View} */
export const inOne = (view, name, set) => ({ ...view, components: view.components.map((one) => (one.name === name ? { ...one, ...set } : one)) });

/** In the middle, as large as on a wide canvas, or less if it has no room. On an upright canvas the same number of pixels.
 * @param {Listed} one @param {[number, number]} canvas @returns {At | null} */
export function startOf({ size, scales }, [wide, high]) {
  if (!size) return null;
  const px = [19.2 * size.width, 10.8 * size.height], most = size.width === 100 ? 1 : 0.92;
  const k = Math.min(Math.min(wide, high) / 1080, (most * wide) / px[0], (most * high) / px[1]);
  // Letters that keep their size need the same height in a narrower box.
  const tall = scales ? k * px[1] : Math.min(most * high, (Math.min(wide, high) / 1080) * px[1]);
  const width = Math.max(1, (100 * k * px[0]) / wide), height = Math.max(1, (100 * tall) / high);
  return { x: round((100 - width) / 2), y: round((100 - height) / 2), width: round(width), height: round(height) };
}

/** In front of all the others. @param {View} view @param {Listed} one @returns {View} */
export function add(view, one) {
  if (view.components.some(({ name }) => name === one.name)) return view;
  const placed = { name: one.name, at: startOf(one, view.canvas), text: 1 };
  // What fills the canvas would hide the rest.
  return { ...view, components: placed.at ? [...view.components, placed] : [placed, ...view.components] };
}
/** @param {View} view @param {string} name @returns {View} */
export const remove = (view, name) => ({ ...view, components: view.components.filter((one) => one.name !== name) });

/** One step to the front, or to the back. @param {View} view @param {string} name @param {1 | -1} way @returns {View} */
export function move(view, name, way) {
  const from = view.components.findIndex((one) => one.name === name), to = from + way;
  if (from < 0 || to < 0 || to >= view.components.length) return view;
  const components = [...view.components];
  [components[from], components[to]] = [components[to], components[from]];
  return { ...view, components };
}

/** It must stay on the canvas a little, or nobody finds it again. @param {At} at @returns {At} */
export function kept({ x, y, width, height }) {
  const [w, h] = [Math.min(200, Math.max(1, width)), Math.min(200, Math.max(1, height))], some = 1;
  return { x: Math.min(100 - some, Math.max(some - w, x)), y: Math.min(100 - some, Math.max(some - h, y)), width: w, height: h };
}

/** Why there can be no view of this name, or nothing. @param {State} state @param {string} name */
export function wrongName({ views }, name) {
  if (!/^[a-z0-9-]{1,30}$/.test(name)) return "Use small letters, digits and -.";
  return views.some((view) => view.name === name) ? "There is a view of that name already." : "";
}

/** The states before and after. Changes with the same `what`, soon after each other, are one. @param {number} together In milliseconds. */
export function history(together = 800) {
  /** @type {State[]} */
  let before = [], after = [];
  let last = "", at = -Infinity;
  return {
    /** @param {State} old @param {string} what @param {number} now */
    keep(old, what, now) {
      if (!what || what !== last || now - at > together) before = [...before, old].slice(-200);
      [last, at, after] = [what, now, []];
    },
    /** @param {State} now @returns {State | undefined} */
    undo(now) {
      const old = before.pop();
      if (old) after.push(now);
      last = "";
      return old;
    },
    /** @param {State} now @returns {State | undefined} */
    redo(now) {
      const next = after.pop();
      if (next) before.push(now);
      last = "";
      return next;
    },
    forget() { [before, after, last] = [[], [], ""]; },
    get can() { return { undo: before.length > 0, redo: after.length > 0 }; },
  };
}

const KINDS = { "All the news": ["*"], Chat: ["message", "crowd", "chat"], Votes: ["vote"], Raids: ["raid"], "Sessions and tasks": ["job"], Claude: ["work", "usage"], Questions: ["question"],
  Hints: ["notice"], Personas: ["speaker", "caption", "cast"], "The stream": ["now", "evening", "flow"], "Your own": [] };
/** The components by what they show, and those of a set together, because they look alike. @param {Listed[]} all @param {string} [search] @returns {[string, Listed[]][]} */
export function grouped(all, search = "") {
  const of = (/** @type {Listed} */ { shows, set }) => (set ? `The ${set} set` : shows.length > 2 ? "All the news" : Object.entries(KINDS).find(([, kinds]) => kinds.includes(shows[0]))?.[0] ?? "Your own");
  const words = search.trim().toLowerCase().split(/\s+/);
  const fits = (/** @type {Listed} */ one) => words.every((word) => `${one.name} ${of(one)} ${one.shows.join(" ")}`.toLowerCase().includes(word));
  const [news, ...kinds] = Object.keys(KINDS), sets = new Set(all.filter(({ set }) => set).map(of));
  return [news, ...sets, ...kinds].map((name) => /** @type {[string, Listed[]]} */ ([name, all.filter((one) => of(one) === name && fits(one))])).filter(([, some]) => some.length);
}
