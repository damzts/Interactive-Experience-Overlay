// @ts-check
// A ring of the instrument, or some arcs of one. What moves is in the stylesheet, so a ring that stands still draws nothing.

/** As long as `orbit-out` in orbit.css. */
export const LEAVE_MS = 400;

/** Between two arcs, in hundredths of the ring. */
const GAP = 1.2;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function ring(el, { r, wide, arcs, state, turns }) {
  if (!el.firstChild) el.innerHTML = '<svg viewBox="-100 -100 200 200"><circle class="under"/><circle class="track"/><g></g></svg>';
  const svg = /** @type {SVGElement} */ (el.firstElementChild), all = /** @type {Element} */ (svg.lastElementChild);
  el.dataset.state = state;
  el.toggleAttribute("data-turns", Boolean(turns));
  el.style.setProperty("--wide", String(wide));
  while (all.children.length > arcs.length) all.lastElementChild?.remove();
  while (all.children.length < arcs.length) all.append(document.createElementNS("http://www.w3.org/2000/svg", "circle"));
  for (const one of svg.querySelectorAll("circle")) {
    one.setAttribute("r", r);
    one.setAttribute("pathLength", "100");
  }
  arcs.forEach((/** @type {{ from: number, part: number, nth?: number }} */ arc, /** @type {number} */ i) => place(/** @type {SVGElement} */ (all.children[i]), arc, arcs.length > 1));
}

/** Also for the small picture beside the words. @param {SVGElement} one @param {{ from: number, part: number, nth?: number }} arc @param {boolean} apart */
export function place(one, { from, part, nth }, apart) {
  one.dataset.nth = String(nth ?? "");
  one.style.setProperty("--from", (100 * from).toFixed(2));
  one.style.setProperty("--part", Math.max(0, 100 * part - (apart && part < 1 ? GAP : 0)).toFixed(2));
}
