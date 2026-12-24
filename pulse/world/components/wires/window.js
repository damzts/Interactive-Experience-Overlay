// The window at her desk. It opens on the line, and goes up when it is over.
import plain from "../../kinds/window.js";
import { beside, hang } from "./hang.js";

export { LEAVE_MS } from "../../kinds/window.js";
const CLICKS_MS = 450, OPENS_MS = 1200, WIDE = 48;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function pane(el, props) {
  const fresh = !el.firstChild;
  plain(el, props);
  if (!fresh) return;
  hang(el, {
    on: "line", cord: 3.4, sway: 0.3, weight: () => 320, opens: OPENS_MS, waits: CLICKS_MS,
    spot(from, to) {
      const w = Math.min(WIDE, to - from);
      return { x: beside(from, to, w) - w / 2, w };
    },
  }, "live" in el.dataset);
}
