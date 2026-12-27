// @ts-check
// What is in and behind the water: its back, the drops, the light of Claude's work, and words.

/** As long as the transition in tide.css. */
export const LEAVE_MS = 500;

/** water.js says how high it is, and where the drops are. @param {HTMLElement} el */
export function back(el) {
  if (!el.firstChild) el.innerHTML = '<svg><path/><path class="drops"/></svg>';
}

/** All of it is in the stylesheet. */
export function glow() {}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export function said(el, { title, text, right }) {
  if (!el.firstChild) el.append(...["b", "span"].map((tag) => document.createElement(tag)));
  [title, text].forEach((words, i) => { el.children[i].textContent = String(words ?? ""); });
  el.toggleAttribute("data-right", Boolean(right));
}
