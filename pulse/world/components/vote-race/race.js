// @ts-check
// The lanes. The stylesheet moves the markers, so a race in which nobody votes draws nothing.

/** As long as the fade in vote-race.css. */
export const LEAVE_MS = 400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function race(el, { state, title, text, lanes }) {
  if (!el.firstChild) el.innerHTML = "<header><b></b><small></small></header><ol></ol>";
  const [head, list] = /** @type {HTMLElement[]} */ ([...el.children]);
  el.dataset.state = state;
  head.children[0].textContent = String(title ?? "");
  head.children[1].textContent = String(text ?? "");
  list.toggleAttribute("data-many", lanes.length > 4);
  while (list.children.length > lanes.length) list.lastElementChild?.remove();
  while (list.children.length < lanes.length) {
    const lane = document.createElement("li");
    lane.append(...["span", "strong", "div"].map((tag) => document.createElement(tag)));
    lane.children[2].append(document.createElement("b"));
    list.append(lane);
  }
  lanes.forEach((/** @type {any} */ { call, text, count, far, first }, /** @type {number} */ i) => {
    const lane = /** @type {HTMLElement} */ (list.children[i]), [name, number, track] = lane.children;
    name.textContent = String(text ?? "");
    number.textContent = String(count ?? 0);
    /** @type {Element} */ (track.firstElementChild).textContent = String(call ?? "");
    lane.style.setProperty("--far", far.toFixed(3));
    lane.toggleAttribute("data-first", Boolean(first));
  });
}
