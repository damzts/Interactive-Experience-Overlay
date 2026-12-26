// @ts-check
// The time to a moment, or since one.
import { short } from "./number.js";

/** How long world.js leaves it on the page after its end. */
export const LEAVE_MS = 300;

/** Milliseconds of 1970, or a date. @param {any} when */
const moment = (when) => (typeof when === "number" ? when : Number(when) || Date.parse(when));

/** @param {any} until @param {any} since @param {number} now */
export function left(until, since, now) {
  const ms = until === undefined ? now - moment(since) : moment(until) - now;
  if (Number.isNaN(ms)) return "";
  // The last second of a countdown is 1 and not 0.
  const all = Math.max(0, until === undefined ? Math.floor(ms / 1000) : Math.ceil(ms / 1000));
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  const two = (/** @type {number} */ part) => String(part).padStart(2, "0");
  return hours ? `${hours}:${two(minutes)}:${two(seconds)}` : `${minutes}:${two(seconds)}`;
}

/** @type {WeakMap<HTMLElement, ReturnType<typeof setTimeout>>} */
const ticks = new WeakMap();

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function timer(el, { title, until, since }) {
  if (!el.firstChild) el.append(...["b", "span"].map((tag) => document.createElement(tag)));
  el.classList.add("card");
  const [name, text] = el.children;
  name.textContent = short(title);
  clearTimeout(ticks.get(el));
  const tick = () => {
    text.textContent = left(until, since, Date.now());
    const goes = el.isConnected && (until === undefined || moment(until) > Date.now());
    if (goes) ticks.set(el, setTimeout(tick, 250));
  };
  tick();
}
