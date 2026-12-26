// @ts-check
// A picture of the owner, from the folder `media`. One that is not there is nothing.
import { known } from "./number.js";

/** How long world.js leaves it on the page after its end. */
export const LEAVE_MS = 300;

/** Where the hub serves it. @param {any} file */
export const address = (file) => (file ? `/media/${String(file).split("/").map(encodeURIComponent).join("/")}` : "");

/** The file of the last step that the value has reached. @param {any} value @param {{ from: number, file: string }[]} steps */
export const reached = (value, steps) => (known(value) ? steps.findLast(({ from }) => Number(value) >= from)?.file : undefined);

/** The same picture so many times. One that is not there takes no room from the others, and what was there stays until the next is loaded.
 * @param {HTMLElement} el @param {any} file @param {number} times */
export function pictures(el, file, times) {
  const from = address(file), all = /** @type {HTMLElement[]} */ ([...el.children]);
  for (const img of all.splice(times)) img.remove();
  if (!from || !el.firstChild) el.hidden = true;
  while (all.length < times) {
    const img = document.createElement("img");
    img.onload = () => { el.hidden = false; };
    img.onerror = () => { el.hidden = true; };
    el.append(img);
    all.push(img);
  }
  for (const img of all) if (img.getAttribute("src") !== from) img.setAttribute("src", from);
  return all;
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function image(el, { file }) {
  pictures(el, file, 1);
}
