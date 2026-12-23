// News that stays up. All cards hang from the line together, one below the other as on the board.
import { NEWS, hang } from "../hang.js";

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

/** A card. `tone` is working, asks, done or failed. With `scroll_seconds` a long
 * text goes by in that time. The page calls this again for every change on the stage, and that must
 * not start the text over. @param {HTMLElement} el @param {Record<string, any>} props */
export default function card(el, props) {
  if (!el.firstChild) el.append(...["b", "p", "small"].map((tag) => document.createElement(tag)));
  if (el.parentElement) put(el.parentElement, "live" in el.dataset);
  el.dataset.tone = String(props.tone ?? "");
  const [title, body, note] = el.children;
  const text = String(props.text ?? "");
  title.textContent = String(props.title ?? "");
  note.textContent = String(props.note ?? "");
  body.toggleAttribute("data-scroll", Boolean(props.scroll_seconds));
  if (!props.scroll_seconds) {
    body.textContent = text;
  } else if (!body.firstElementChild || body.textContent !== text) {
    const long = document.createElement("span");
    long.textContent = text;
    long.style.animationDuration = `${Number(props.scroll_seconds)}s`;
    body.replaceChildren(long);
  }
}
