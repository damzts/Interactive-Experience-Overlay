// A drawing over the whole width of the component. It is made again only when the canvas has another size.
import { animate } from "../../kit.js";

/** `draw` gets the drawing and how wide the component is, in the unit of the drawing.
 * @param {HTMLElement} el @param {(svg: SVGSVGElement, width: number) => void} draw */
export function fit(el, draw) {
  el.innerHTML = `<svg viewBox="0 0 100 100"></svg>`;
  const svg = /** @type {SVGSVGElement} */ (el.firstChild);
  let size = "";
  const step = () => {
    const now = `${innerWidth} ${innerHeight}`;
    if (now === size) return false;
    size = now;
    draw(svg, (100 * el.getBoundingClientRect().width) / svg.getBoundingClientRect().width);
    return false;
  };
  step();
  animate(el, step);
}
