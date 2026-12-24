/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function text(el, props) {
  el.textContent = String(props.text ?? "");
  el.style.color = props.color ?? "";
  if (props.by) el.dataset.by = String(props.by);
  if (props.tone) el.dataset.tone = String(props.tone);
  if (props.about) el.dataset.about = String(props.about);
}
