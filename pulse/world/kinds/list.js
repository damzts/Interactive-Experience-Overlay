// @ts-check
// A line for each of several things.
import { short } from "./number.js";

export { LEAVE_MS } from "./number.js";

/** A title, and a line for each row with one element for each of the `tags`. The lines that are there stay, so that what changes
 * in one can move. @param {HTMLElement} el @param {any} title @param {any[]} rows @param {string[]} tags @returns {HTMLElement[][]} */
export function lines(el, title, rows, tags) {
  el.classList.add("card");
  if (!el.firstChild) el.append(document.createElement("b"));
  const [name, ...all] = [...el.children];
  name.textContent = short(title);
  for (const line of all.splice(rows.length)) line.remove();
  while (all.length < rows.length) {
    const line = document.createElement("p");
    line.append(...tags.map((tag) => document.createElement(tag)));
    el.append(line);
    all.push(line);
  }
  return all.map((line) => /** @type {HTMLElement[]} */ ([...line.children]));
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function list(el, { title, rows }) {
  for (const [i, [text, value]] of lines(el, title, rows, ["span", "span"]).entries()) {
    text.textContent = short(rows[i].text);
    value.textContent = short(rows[i].value);
  }
}
