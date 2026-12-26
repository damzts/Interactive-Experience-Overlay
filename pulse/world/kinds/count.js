// @ts-check
// A picture of the owner as many times as a value says. What is missing to the most is dim.
import { pictures } from "./image.js";
import { known } from "./number.js";

/** How long world.js leaves it on the page after its end. */
export const LEAVE_MS = 300;

/** More than one can count at a glance, and each is an element. */
const MOST = 20;
/** @param {any} value */
const whole = (value) => Math.min(MOST, Math.max(0, Math.floor(Number(value))));

/** How many are there, and how many of them are not dim. @param {any} value @param {any} [most] */
export function counted(value, most) {
  if (!known(value)) return { all: 0, full: 0 };
  const all = whole(known(most) ? most : value);
  return { all, full: Math.min(all, whole(value)) };
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function count(el, { file, value, most }) {
  const { all, full } = counted(value, most);
  el.style.setProperty("--all", String(all));
  for (const [i, img] of pictures(el, file, all).entries()) img.toggleAttribute("data-missing", i >= full);
}
