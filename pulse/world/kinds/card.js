// News that stays up.

export { LEAVE_MS } from "./number.js";

/** A card. `tone` is working, asks, done or failed. With `scroll_seconds` a long
 * text goes by in that time. The page calls this again for every change on the stage, and that must
 * not start the text over. @param {HTMLElement} el @param {Record<string, any>} props */
export default function card(el, props) {
  if (!el.firstChild) el.append(...["b", "p", "small"].map((tag) => document.createElement(tag)));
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
