// @ts-check
// A persona that viewers can call: its picture, its name, and whether it waits, thinks or talks. The stylesheet of each look has the rest.
import { picture } from "./face.js";

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function person(el, { name, src, does, color, nth, all }) {
  if (!el.firstChild) el.innerHTML = '<div class="face"></div><b></b><i></i>';
  const [face, title] = /** @type {HTMLElement[]} */ ([...el.children]);
  title.textContent = String(name ?? "");
  el.dataset.does = does;
  for (const [key, value] of Object.entries({ "--nth": nth, "--of": all, "--own": color ?? "" })) el.style.setProperty(key, String(value));
  picture(el, face, src);
}
