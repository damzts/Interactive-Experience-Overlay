// @ts-check
// One thought. `back` is how many are in front of it. Without words it is three dots.

/** As long as it takes to fold up in work-thought.css. */
export const LEAVE_MS = 400;
/** From so many letters on it is written smaller, and has a line more. */
const LONG = 38;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function thought(el, { text, back }) {
  const p = el.firstElementChild ?? el.appendChild(document.createElement("p"));
  if (text) p.textContent = text;
  else if (p.children.length !== 3) p.replaceChildren(...[0, 1, 2].map(() => document.createElement("i")));
  el.toggleAttribute("data-long", [...text].length > LONG);
  el.dataset.back = String(back);
}
