// @ts-check
// A picture of the owner, from the folder `media`. One that is not there is nothing.

/** Where the hub serves it. @param {any} file */
export const address = (file) => (file ? `/media/${String(file).split("/").map(encodeURIComponent).join("/")}` : "");

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function image(el, { file }) {
  const from = address(file);
  el.style.backgroundImage = from && `url("${from}")`;
}
