// What was used so far, in a few letters.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function spent(el, { text }) {
  el.textContent = String(text ?? "");
}
