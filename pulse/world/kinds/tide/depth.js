// @ts-check
// What is in and behind the water: its back, the drops, and the light of Claude's work.

/** As long as the transition in tide.css. */
export const LEAVE_MS = 500;

/** water.js says how high it is, and where the drops are. @param {HTMLElement} el */
export function back(el) {
  if (!el.firstChild) el.innerHTML = '<svg><path/><path class="drops"/></svg>';
}

/** All of it is in the stylesheet. */
export function glow() {}
