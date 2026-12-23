// A window at her desk: a title, a text and a note. It opens on the line, and goes up when it is over. world.css has the
// motion of her cursor, and nothing waits for it.
import { beside, hang } from "../hang.js";

/** As long as the window takes to leave, after the cursor has clicked. */
export const LEAVE_MS = 850;
const CLICKS_MS = 450, OPENS_MS = 1200, WIDE = 48;
/** Longer than the wall takes to draw the message that the window is about. */
const LOOK_MS = 300;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function pane(el, props) {
  if (!el.firstChild) {
    el.innerHTML = '<div><header><b></b><i>✕</i></header><p></p><small></small></div>'
      + '<svg class="hand" viewBox="0 0 24 24"><path d="M3 2 L3 19 L7.6 15 L10.6 21.6 L13.6 20.2 L10.7 13.8 L17 13.4 Z"/></svg>';
    setTimeout(() => open(el, props.about), LOOK_MS);
    hang(el, {
      on: "line", cord: 3.4, sway: 0.3, weight: () => 320, opens: OPENS_MS, waits: CLICKS_MS,
      spot(from, to) {
        const w = Math.min(WIDE, to - from);
        return { x: beside(from, to, w) - w / 2, w };
      },
    }, "live" in el.dataset);
  }
  const shown = { b: props.title, p: props.text, small: props.note };
  for (const [tag, text] of Object.entries(shown)) {
    /** @type {HTMLElement} */ (el.querySelector(tag)).textContent = String(text ?? "");
  }
}

/** Tells the stylesheet where the cursor starts and what it picks. Without a message on screen it goes
 * to the window. @param {HTMLElement} el @param {unknown} about */
function open(el, about) {
  if (!el.isConnected || el.hasAttribute("data-leaving")) return;
  const own = el.getBoundingClientRect();
  const lines = /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll("#chat > .text"));
  const line = [...lines].find((l) => about && l.dataset.about === about);
  line?.toggleAttribute("data-picked", true);
  const message = line?.getBoundingClientRect();
  const she = document.getElementById("persona")?.getBoundingClientRect();
  const place = (/** @type {string} */ name, /** @type {number} */ x, /** @type {number} */ y) => {
    el.style.setProperty(`--${name}-x`, `${x - own.left}px`);
    el.style.setProperty(`--${name}-y`, `${y - own.top}px`);
  };
  place("hand", she ? she.left : own.right, she ? she.top + she.height * 0.2 : own.bottom);
  place("pick", message ? message.left + message.width * 0.8 : own.left, message ? message.top + message.height * 0.5 : own.bottom);
  el.toggleAttribute("data-open", true);
}
