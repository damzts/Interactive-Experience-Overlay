// @ts-check
// One value on a round dial, for a glance from far away.
import { part, short, tone } from "./number.js";

export { LEAVE_MS } from "./number.js";

/** Two thirds of a circle, open at the bottom. world.css turns the needle as far. */
const WAY = 'pathLength="100" d="M11.9 72A44 44 0 1 1 88.1 72"';

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function dial(el, props) {
  const { title, value, unit, least, most } = props;
  if (!el.firstChild) {
    el.innerHTML = `<b></b><div><svg viewBox="0 0 100 78"><path ${WAY}/><path ${WAY}/><path d="M50 12L45 22H55Z"/></svg><strong></strong><small></small></div>`;
  }
  el.classList.add("card");
  const [name, text, note] = /** @type {NodeListOf<HTMLElement>} */ (el.querySelectorAll("b, strong, small"));
  name.textContent = short(title);
  text.textContent = short(value);
  text.style.setProperty("--letters", String(text.textContent.length));
  note.textContent = short(unit);
  const full = part(value, least, most);
  el.toggleAttribute("data-blank", full === undefined);
  el.style.setProperty("--part", String(full ?? 0));
  el.dataset.tone = tone(props);
}
