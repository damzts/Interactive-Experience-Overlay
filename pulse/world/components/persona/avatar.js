// The persona on screen: the host's picture, or a face drawn in CSS when there is none. While she thinks she only looks in from
// the edge, and she steps out to talk. persona.css has both, and the look of each mood.

/** As long as the fade in persona.css. */
export const LEAVE_MS = 1500;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function avatar(el, props) {
  el.dataset.mood = String(props.mood ?? "neutral");
  el.dataset.nth = String(props.nth ?? 0);
  el.toggleAttribute("data-talking", Boolean(props.talking));
  el.toggleAttribute("data-thinking", Boolean(props.thinking));
  el.toggleAttribute("data-picture", Boolean(props.src));
  el.style.backgroundImage = props.src ? `url("${props.src}")` : "";
  if (props.src) el.replaceChildren();
  else if (!el.firstChild) el.innerHTML = "<i></i><i></i><b></b>";
}
