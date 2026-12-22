/** News that stays up. `tone` is working, asks, done or failed.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export default function card(el, props) {
  if (!el.firstChild) el.append(...["b", "p", "small"].map((tag) => document.createElement(tag)));
  el.dataset.tone = String(props.tone ?? "");
  [props.title, props.text, props.note].forEach((text, i) => { el.children[i].textContent = String(text ?? ""); });
}
