// @ts-check
// A small light for each of several things. One that is not lit is only a ring.
import { lines } from "./list.js";
import { short } from "./number.js";

export { LEAVE_MS } from "./number.js";

const DARK = ["", "0", "false", "off"];

/** Programs write yes and no in many ways. @param {any} value */
export const lit = (value) => value === true || (typeof value === "number" && value > 0)
  || (typeof value === "string" && !DARK.includes(value.trim().toLowerCase()));

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function lights(el, { title, rows }) {
  for (const [i, [light, text]] of lines(el, title, rows, ["i", "span"]).entries()) {
    light.toggleAttribute("data-lit", lit(rows[i].lit));
    text.textContent = short(rows[i].text);
  }
}
