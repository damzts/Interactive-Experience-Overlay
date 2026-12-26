// @ts-check
// The bars at the end of the paper: one for each message. The newest is at the right, and the first ones leave at the left.

/** As wide as the paper, in units of the thinnest bar. */
export const WIDE = 96;
const GAP = 1.4;

/** No two that follow each other look the same, and a message always has the same one. @param {number} message */
const thick = (message) => 1 + ((message * 7) % 5) * 0.55;

/** Where each bar begins, and how wide it is. @param {number} messages @returns {[number, number][]} */
export function bars(messages) {
  /** @type {[number, number][]} */
  const all = [];
  let used = 0;
  for (let message = messages; message > 0 && used < WIDE; message--) {
    used += thick(message) + GAP;
    all.unshift([-used, thick(message)]);
  }
  const from = Math.min(WIDE, used);
  return all.map(([x, wide]) => [from + x, wide]);
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function code(el, { messages }) {
  if (!el.firstChild) el.innerHTML = `<svg viewBox="0 0 ${WIDE} 10" preserveAspectRatio="none"><path/></svg><small></small>`;
  el.toggleAttribute("data-none", !messages);
  el.querySelector("path")?.setAttribute("d", bars(messages).map(([x, wide]) => `M${x.toFixed(2)} 0h${wide.toFixed(2)}v10h-${wide.toFixed(2)}z`).join(""));
  /** @type {Element} */ (el.lastElementChild).textContent = String(messages);
}
