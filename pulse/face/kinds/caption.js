import text from "./text.js";

/** Placed by the stylesheet unless the prop says where. `tone` is the kind of line.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export default function caption(el, props) {
  el.dataset.tone = String(props.tone ?? "");
  text(el, props);
}
