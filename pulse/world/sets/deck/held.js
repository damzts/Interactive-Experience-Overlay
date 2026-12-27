// A card in the hand. A large one is read, and of the others only the left edge is seen, so all they say is kept in that.
import { report } from "../../kit.js";
import card from "../../kinds/card.js";

/** As long as it takes to be played, in deck.css. */
export const LEAVE_MS = 450;
/** @type {Record<string, string>} */
const MARKS = { working: "▸", done: "✓", failed: "✕" };
/** From so many letters on they are smaller, and up to so many larger. */
const LONG = 120, SHORT = 60;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function held(el, props) {
  if (!el.firstChild) el.innerHTML = '<div class="moves"><div class="face"><div class="art"></div><i></i><div class="said"></div><i></i></div></div>';
  const [art, mark, said, seal] = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.querySelector(".face")).children]);
  // The edge has no room for the words of an answer.
  /** @type {{ call: string, count: number }[]} */
  const rows = props.rows ?? [], counts = rows.map(({ call, count }) => `${call}  ${count}`).join("\n");
  card(said, { ...props, text: !props.large && counts ? counts : props.text });
  mark.textContent = seal.textContent = props.mark ?? MARKS[props.tone] ?? "";
  put(el, props);
  Object.assign(el.dataset, { of: props.of, tone: String(props.tone ?? "") });
  el.style.setProperty("--peek", props.peek.toFixed(2));
  el.style.setProperty("--deck-part", String(Number.isFinite(props.used) ? Math.min(1, Math.max(0, props.used)) : 0));
  el.toggleAttribute("data-large", props.large);
  el.toggleAttribute("data-used", typeof props.used === "number");
  el.toggleAttribute("data-thought", Boolean(props.thought));
  const letters = `${props.title ?? ""}${props.text ?? ""}`.length;
  el.toggleAttribute("data-long", letters > LONG);
  el.toggleAttribute("data-short", letters <= SHORT);
  picture(el, art, props.src ?? "");
}

/** Where a card is, for all that lie on the table. `nth` is its place in the hand, by which table.js moves it.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export function put(el, { x, wide, turn = 0, down = 0, nth }) {
  el.dataset.place = String(nth);
  for (const [name, value] of Object.entries({ x, wide, turn, down })) el.style.setProperty(`--${name}`, value.toFixed(2));
}

/** The owner's picture, once it can be drawn. Without one the card has only words. @param {HTMLElement} el @param {HTMLElement} art @param {string} src */
export async function picture(el, art, src) {
  if ((el.dataset.src ?? "") === src) return;
  el.dataset.src = src;
  if (!src) return art.replaceChildren();
  const next = new Image();
  next.src = src;
  try {
    await next.decode();
  } catch {
    return report(`cannot show the picture ${src}`);
  }
  // Another one was wanted meanwhile.
  if (el.dataset.src === src) art.replaceChildren(next);
}
