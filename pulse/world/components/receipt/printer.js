// @ts-check
// Where the paper comes out. Its light is on while Claude thinks.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function printer(el, { busy }) {
  if (!el.firstChild) el.append(document.createElement("i"));
  el.toggleAttribute("data-busy", Boolean(busy));
}
