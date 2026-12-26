// The persona on screen: the owner's picture. While she thinks she only looks in from the edge, and she steps out to talk.
// persona.css has both.

/** As long as the fade in persona.css. */
export const LEAVE_MS = 1500;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function avatar(el, props) {
  el.toggleAttribute("data-talking", Boolean(props.talking));
  el.toggleAttribute("data-thinking", Boolean(props.thinking));
  el.style.backgroundImage = `url("${props.src}")`;
}
