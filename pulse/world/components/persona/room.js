// Chat and the captions step aside for her, and come back when she is gone. It is not seen itself.
import { place } from "./place.js";

const GIVE = ["caption", "chat"];
/** She is still seen for so long. */
const GOES = "0.9s";
/** Between her and what is beside her, of the width of the canvas. */
const GAP = 0.01;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function room(el, { sides }) {
  const she = /** @type {HTMLElement} */ (el.closest(".component"));
  // Who is only ever in one place was put there by the owner, and so was what is beside her.
  const all = sides.some(Boolean) ? sides.map((/** @type {string | undefined} */ side) => place(she, side)) : [];
  for (const name of GIVE) {
    const box = document.getElementById(name);
    if (!box) continue;
    const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = box;
    let from = 0, to = innerWidth;
    for (const one of all) {
      if (one.bottom <= top || one.top >= top + height) continue;
      if (one.at.endsWith("left")) from = Math.max(from, one.right + GAP * innerWidth);
      else to = Math.min(to, one.left - GAP * innerWidth);
    }
    const fits = Math.min(width, to - from), x = Math.max(from, Math.min(left, to - fits)) - left;
    box.style.translate = x ? `${x}px` : "";
    box.style.paddingRight = fits < width ? `${width - fits}px` : "";
    box.style.transitionDelay = all.length ? "" : GOES;
  }
}
