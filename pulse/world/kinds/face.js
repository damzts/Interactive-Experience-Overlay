// @ts-check
// A picture of the owner's in a card.
import { report } from "../kit.js";

/** It comes once it can be drawn. Without one the box is empty. @param {HTMLElement} el Who has it. @param {HTMLElement} box @param {string} src */
export async function picture(el, box, src) {
  if ((el.dataset.src ?? "") === src) return;
  el.dataset.src = src;
  if (!src) return box.replaceChildren();
  const next = new Image();
  next.src = src;
  try {
    await next.decode();
  } catch {
    return report(`cannot show the picture ${src}`);
  }
  // Another one was wanted meanwhile.
  if (el.dataset.src === src) box.replaceChildren(next);
}
