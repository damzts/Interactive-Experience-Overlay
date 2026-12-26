// An answer of a vote. The more have chosen it, the higher it stands, and the one that wins is turned over once.
import { put } from "./held.js";

export { LEAVE_MS } from "./held.js";

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function answer(el, props) {
  if (!el.firstChild) el.innerHTML = '<div class="moves"><div class="face"><b></b><strong></strong><span></span></div><div class="back"></div></div>';
  [props.call, props.count, props.text].forEach((text, i) => { el.querySelectorAll(".face > *")[i].textContent = String(text ?? ""); });
  put(el, props);
  el.style.setProperty("--high", props.high.toFixed(3));
  el.toggleAttribute("data-won", Boolean(props.won));
}
