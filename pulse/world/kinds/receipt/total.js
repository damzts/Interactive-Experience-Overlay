// @ts-check
// What was used so far, as the sum below a bill.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function total(el, { title, cost, tokens }) {
  if (!el.firstChild) el.append(...["b", "span", "strong"].map((tag) => document.createElement(tag)));
  // Without a cost the tokens are the sum.
  [title, cost ? tokens : "", cost || tokens].forEach((words, i) => { el.children[i].textContent = String(words ?? ""); });
}
