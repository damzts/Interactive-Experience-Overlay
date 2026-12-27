// @ts-check
// The ring and what its colours stand for. All that moves is in the stylesheet, so a vote that stands still draws nothing.

/** As long as the fade in vote-pie.css. */
export const LEAVE_MS = 400;
/** Between two arcs, in hundredths of the ring. */
const GAP = 1.5;
const RING = '<div class="ring"><svg viewBox="0 0 100 100"><circle/><g></g></svg><strong></strong></div><div class="says"><b></b><ol></ol><small></small></div>';

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function pie(el, { state, question, rows, text, middle }) {
  if (!el.firstChild) el.innerHTML = RING;
  const find = (/** @type {string} */ what) => /** @type {HTMLElement} */ (el.querySelector(what));
  el.dataset.state = state;
  find("strong").textContent = String(middle ?? "");
  find("b").textContent = String(question ?? "");
  find("small").textContent = String(text ?? "");
  const arcs = find("g"), list = find("ol");
  list.toggleAttribute("data-many", rows.length > 4);
  while (list.children.length > rows.length) [arcs, list].forEach((all) => all.lastElementChild?.remove());
  while (list.children.length < rows.length) {
    arcs.append(document.createElementNS("http://www.w3.org/2000/svg", "circle"));
    const row = document.createElement("li");
    row.append(...["i", "b", "span", "strong"].map((tag) => document.createElement(tag)));
    list.append(row);
  }
  const apart = rows.filter((/** @type {any} */ { part }) => part > 0).length > 1 ? GAP : 0;
  rows.forEach((/** @type {any} */ { call, text, count, won, start, part }, /** @type {number} */ i) => {
    const arc = /** @type {SVGElement} */ (arcs.children[i]), row = /** @type {HTMLElement} */ (list.children[i]);
    arc.style.setProperty("--start", start.toFixed(2));
    arc.style.setProperty("--part", (part && Math.max(0.5, part - apart)).toFixed(2));
    [call, text, count].forEach((one, n) => { row.children[n + 1].textContent = String(one ?? ""); });
    row.toggleAttribute("data-won", Boolean(won));
  });
}
