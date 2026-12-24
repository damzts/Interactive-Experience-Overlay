// A light in the lamp at `on`, for as long as somebody is at work. Without the lamp there is none.
import { place, width } from "../../kit.js";

/** As long as it takes to go out in world.css. */
export const LEAVE_MS = 400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function lamp(el, props) {
  const spot = place(String(props.on))?.at(0);
  el.style.display = spot ? "" : "none";
  if (!spot) return;
  el.style.right = `calc(${(width() - spot[0]).toFixed(2)} * var(--u))`;
  el.style.top = `calc(${spot[1].toFixed(2)} * var(--u))`;
}
