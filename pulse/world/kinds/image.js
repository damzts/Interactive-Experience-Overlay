// @ts-check
// A picture of the owner, from the folder `media`. One that is not there is nothing.

/** Where the hub serves it. @param {any} file */
export const address = (file) => (file ? `/media/${String(file).split("/").map(encodeURIComponent).join("/")}` : "");

/** One that is not there takes no room from the others, and what was there stays until the next is loaded.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export default function image(el, { file }) {
  if (!el.firstChild) {
    const made = document.createElement("img");
    el.hidden = true;
    made.onload = () => { el.hidden = false; };
    made.onerror = () => { el.hidden = true; };
    el.append(made);
  }
  const img = /** @type {HTMLImageElement} */ (el.firstChild), from = address(file);
  if (!from) el.hidden = true;
  if (img.getAttribute("src") !== from) img.setAttribute("src", from);
}
