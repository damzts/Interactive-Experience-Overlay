// @ts-check
// A line for each of several things.
import { short } from "./number.js";

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function list(el, { title, rows }) {
  el.classList.add("card");
  const name = document.createElement("b");
  name.textContent = short(title);
  el.replaceChildren(name, ...rows.map((/** @type {{ text: any, value: any }} */ row) => {
    const line = document.createElement("p");
    line.append(...[row.text, row.value].map((one) => {
      const part = document.createElement("span");
      part.textContent = short(one);
      return part;
    }));
    return line;
  }));
}
