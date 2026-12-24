// What was used so far: a needle on the dial at `on`, which shows the numbers for some seconds after each change. Without the
// dial it is a card.
import { place, width } from "../../kit.js";
import card from "./card.js";

const SHOWS_MS = 6000;
/** The dollars at the two ends of the dial. Each third of it is ten times as much. */
const LEAST = 0.01, MOST = 10, TURN = 115;
/** @type {WeakMap<HTMLElement, ReturnType<typeof setTimeout>>} */
const closing = new WeakMap();

/** Where the needle points, in degrees from the top. @param {number} usd */
export const angle = (usd) => TURN * (2 * Math.min(1, Math.log10(Math.max(LEAST, usd) / LEAST) / Math.log10(MOST / LEAST)) - 1);

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function meter(el, props) {
  const was = el.children[1]?.textContent;
  card(el, props);
  el.classList.add("card");
  if (el.children.length === 3) el.insertAdjacentHTML("beforeend", "<i></i><div><strong></strong><span></span></div>");
  const spot = place(String(props.on))?.at(0);
  el.toggleAttribute("data-bolted", Boolean(spot));
  if (!spot) return;
  el.style.right = `calc(${(width() - spot[0]).toFixed(2)} * var(--u))`;
  el.style.top = `calc(${spot[1].toFixed(2)} * var(--u))`;
  /** @type {HTMLElement} */ (el.querySelector("i")).style.rotate = `${angle(Number(props.usd)).toFixed(1)}deg`;
  const [cost, tokens] = /** @type {NodeListOf<HTMLElement>} */ (el.querySelectorAll("strong, span"));
  cost.textContent = String(props.cost ?? "");
  tokens.textContent = String(props.tokens ?? "");
  // A page that was opened later shows only the needle.
  if (was === el.children[1].textContent || (was === undefined && !("live" in el.dataset))) return;
  el.toggleAttribute("data-open", true);
  clearTimeout(closing.get(el));
  closing.set(el, setTimeout(() => el.removeAttribute("data-open"), SHOWS_MS));
}
