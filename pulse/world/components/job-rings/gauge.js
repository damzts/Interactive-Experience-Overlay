// @ts-check
// A ring that fills, what is inside it, and the words beside it. All that moves is in the stylesheet.
import card from "../../kinds/card.js";

/** As long as the transition in job-rings.css. */
export const LEAVE_MS = 400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function gauge(el, { inside, tone, part, turns, words, jobs }) {
  if (!el.firstChild) el.innerHTML = '<div class="words"></div><div class="ring"><svg viewBox="-50 -50 100 100"><circle r="41"/><circle r="41" pathLength="100"/></svg><strong></strong></div>';
  const [said, ring] = /** @type {HTMLElement[]} */ ([...el.children]);
  el.dataset.tone = tone;
  el.dataset.jobs = String(jobs);
  el.toggleAttribute("data-turns", turns);
  el.style.setProperty("--part", (100 * part).toFixed(1));
  /** @type {Element} */ (ring.lastElementChild).textContent = inside;
  said.hidden = !words;
  if (words) card(said, { ...words, tone });
}
