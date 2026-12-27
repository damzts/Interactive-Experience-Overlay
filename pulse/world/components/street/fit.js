// A drawing over the whole width of the component. It is made again only when that has another size.

/** `draw` gets the drawing and how wide the component is, in the unit of the drawing.
 * @param {HTMLElement} el @param {(svg: SVGSVGElement, width: number) => void} draw */
export function fit(el, draw) {
  el.innerHTML = `<svg viewBox="0 0 100 100"></svg>`;
  const svg = /** @type {SVGSVGElement} */ (el.firstChild);
  let drawn = 0;
  const step = () => {
    const width = (100 * el.getBoundingClientRect().width) / svg.getBoundingClientRect().width;
    if (!Number.isFinite(width) || width === drawn) return;
    drawn = width;
    draw(svg, width);
  };
  step();
  const sizes = new ResizeObserver(step);
  sizes.observe(el);
  sizes.observe(svg);
}
