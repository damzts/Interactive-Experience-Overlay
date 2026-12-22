/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function text(el, props) {
  el.textContent = String(props.text ?? "");
  el.style.color = props.color ?? "";
  if (props.about) el.dataset.about = String(props.about);
}
