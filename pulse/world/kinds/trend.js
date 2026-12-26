// @ts-check
// How a value went, newest at the right.
import { short } from "./number.js";

export { LEAVE_MS } from "./number.js";

/** The way of the line in a box of 100 by 30. Without a least and a most, it fills the height.
 * @param {[number, number][]} points @param {number} ms @param {any} [least] @param {any} [most] */
export function way(points, ms, least, most) {
  if (!points.length) return "";
  const values = points.map(([, value]) => value), end = points[points.length - 1][0];
  const low = Number(least ?? Math.min(...values)), high = Number(most ?? Math.max(...values));
  const y = (/** @type {number} */ value) => (high > low ? 30 - 30 * Math.min(1, Math.max(0, (value - low) / (high - low))) : 15);
  return points.map(([at, value], i) => `${i ? "L" : "M"}${(100 - (100 * (end - at)) / ms).toFixed(1)} ${y(value).toFixed(1)}`).join("");
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function trend(el, { title, value, unit, points, ms, least, most }) {
  if (!el.firstChild) el.innerHTML = '<b></b><span></span><svg viewBox="0 0 100 30" preserveAspectRatio="none"><path vector-effect="non-scaling-stroke"/></svg>';
  el.classList.add("card");
  const [name, text, svg] = el.children;
  name.textContent = short(title);
  text.textContent = [short(value), short(unit)].filter(Boolean).join(" ");
  svg.firstElementChild?.setAttribute("d", way(points, ms, least, most));
}
