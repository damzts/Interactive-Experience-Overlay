// @ts-check
// One value, with a bar if there is a most.

/** As long as the fade in world.css. */
export const LEAVE_MS = 300;

/** Not more digits than one can read. @param {any} value */
export const short = (value) => (typeof value === "number" ? String(Math.round(100 * value) / 100) : typeof value === "object" ? "" : String(value ?? ""));
/** @param {any} value */
export const known = (value) => value !== undefined && value !== null && value !== "" && Number.isFinite(Number(value));

/** How much of the way from the least to the most it is, from 0 to 1. Nothing if there is no such way.
 * @param {any} value @param {any} least @param {any} most */
export function part(value, least, most) {
  const from = known(least) ? Number(least) : 0;
  if (!known(value) || !known(most) || Number(most) <= from) return undefined;
  return Math.min(1, Math.max(0, (Number(value) - from) / (Number(most) - from)));
}

/** The tone of a value, which is that of a failure where the owner wants a warning. @param {Record<string, any>} props */
export const tone = ({ value, warn_above, warn_below }) => (known(value)
  && ((known(warn_above) && Number(value) > Number(warn_above)) || (known(warn_below) && Number(value) < Number(warn_below))) ? "failed" : "");

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function number(el, props) {
  const { title, value, unit, least, most } = props;
  if (!el.firstChild) el.append(...["b", "span", "i"].map((tag) => document.createElement(tag)));
  const [name, text, bar] = /** @type {HTMLElement[]} */ ([...el.children]);
  el.classList.add("card");
  name.textContent = short(title);
  text.textContent = [short(value), short(unit)].filter(Boolean).join(" ");
  const full = part(value, least, most);
  bar.hidden = full === undefined;
  bar.style.setProperty("--part", String(full ?? 0));
  el.dataset.tone = tone(props);
}
