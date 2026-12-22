// The persona on screen: a face drawn in CSS, coloured by mood.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function avatar(el, props) {
  el.dataset.mood = String(props.mood ?? "neutral");
  el.toggleAttribute("data-talking", Boolean(props.talking));
  if (!el.firstChild) el.innerHTML = "<i></i><i></i><b></b>";
}
