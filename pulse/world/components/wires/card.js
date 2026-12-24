// A card on the board. All cards hang from the line together, one below the other.
import plain from "../../kinds/card.js";
import { NEWS, hang } from "./hang.js";

/** The last one goes up with the board, and the others go at once. */
export const LEAVE_MS = 450;
/** The boards that hang. @type {WeakSet<HTMLElement>} */
const boards = new WeakSet();

/** @param {HTMLElement} board @param {boolean} live */
function put(board, live) {
  if (boards.has(board)) return;
  boards.add(board);
  hang(board, {
    on: "line", cord: 2.4, sway: 0, weight: () => 260,
    spot: (from, to) => ({ x: to - Math.min(NEWS, to - from) / 2, w: Math.min(NEWS, to - from) }),
    gone: () => ![...board.querySelectorAll(".card")].some((card) => !card.matches("[data-leaving], [data-bolted]")),
  }, live);
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function card(el, props) {
  plain(el, props);
  if (el.parentElement) put(el.parentElement, "live" in el.dataset);
}
