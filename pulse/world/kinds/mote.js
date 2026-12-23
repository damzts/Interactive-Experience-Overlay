// A speck of the world: it drifts, flickers in a glitch, or pulses when chat speaks.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function mote(el, props) {
  el.dataset.style = String(props.style ?? "drift");
  el.style.width = `${props.w ?? 1}%`;
}
