// @ts-check
// One value, with a bar if there is a most.

/** Not more digits than one can read. @param {any} value */
export const short = (value) => (typeof value === "number" ? String(Math.round(100 * value) / 100) : typeof value === "object" ? "" : String(value ?? ""));
/** @param {any} value */
const known = (value) => value !== undefined && value !== null && value !== "" && Number.isFinite(Number(value));

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function number(el, { title, value, unit, least, most, warn_above, warn_below }) {
  if (!el.firstChild) el.append(...["b", "span", "i"].map((tag) => document.createElement(tag)));
  const [name, text, bar] = /** @type {HTMLElement[]} */ ([...el.children]);
  el.classList.add("card");
  name.textContent = short(title);
  text.textContent = [short(value), short(unit)].filter(Boolean).join(" ");
  const from = known(least) ? Number(least) : 0;
  bar.hidden = !known(most) || !known(value) || Number(most) <= from;
  bar.style.setProperty("--part", String(Math.min(1, Math.max(0, (Number(value) - from) / (Number(most) - from))) || 0));
  const warns = known(value) && ((known(warn_above) && Number(value) > Number(warn_above)) || (known(warn_below) && Number(value) < Number(warn_below)));
  el.dataset.tone = warns ? "failed" : "";
}
