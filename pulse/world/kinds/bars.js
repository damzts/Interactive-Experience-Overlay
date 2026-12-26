// @ts-check
// Several things compared, with a bar for each.
import { lines } from "./list.js";
import { part, short } from "./number.js";

export { LEAVE_MS } from "./number.js";

/** How long each bar is, from 0 to 1. Without a most, the longest one is full. @param {any[]} values @param {any} [most] */
export function lengths(values, most) {
  const full = Number(most) > 0 ? most : Math.max(0, ...values.map(Number).filter(Number.isFinite));
  return values.map((value) => part(value, 0, full) ?? 0);
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function bars(el, { title, rows, most }) {
  const long = lengths(rows.map((/** @type {{ value: any }} */ row) => row.value), most);
  for (const [i, [text, value, bar]] of lines(el, title, rows, ["span", "span", "i"]).entries()) {
    text.textContent = short(rows[i].text);
    value.textContent = short(rows[i].value);
    bar.style.setProperty("--part", String(long[i]));
  }
}
