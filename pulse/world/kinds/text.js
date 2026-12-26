/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function text(el, props) {
  el.textContent = String(props.text ?? "");
  if (props.name) {
    const name = document.createElement("b");
    name.textContent = String(props.name);
    el.prepend(name, " ");
  }
  if (props.nth !== undefined) el.dataset.nth = String(props.nth);
  // A stranger picked it. A stylesheet takes what is a colour, and passes over the rest.
  if (props.color) el.style.setProperty("--who", String(props.color));
  else el.style.removeProperty("--who");
  if (props.by) el.dataset.by = String(props.by);
  if (props.tone) el.dataset.tone = String(props.tone);
  if (props.about) el.dataset.about = String(props.about);
}
