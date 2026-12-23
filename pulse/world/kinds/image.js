/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function image(el, props) {
  el.style.backgroundImage = props.src ? `url("${props.src}")` : "";
  el.style.width = `${props.w ?? 10}%`;
  el.style.height = `${props.h ?? 10}%`;
}
