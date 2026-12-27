// The card of a persona. It is low and dim until its persona is called, rises when that thinks, and is lit while it talks.
import { picture } from "../face.js";

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function person(el, { name, src, does, color, nth, of, place }) {
  if (!el.firstChild) el.innerHTML = '<div class="moves"><div class="face"><div class="back"></div><div class="art"></div><b></b><i></i></div></div>';
  const [, art, title] = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.querySelector(".face")).children]);
  title.textContent = String(name ?? "");
  // table.js moves it by that.
  Object.assign(el.dataset, { does, place: String(place) });
  for (const [key, value] of Object.entries({ "--nth": nth, "--of": of, "--own": color ?? "" })) el.style.setProperty(key, String(value));
  picture(el, art, src);
}
