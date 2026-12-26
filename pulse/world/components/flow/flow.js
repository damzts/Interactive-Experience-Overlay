// The hub itself: { nodes: [{ who, count }] }. A thicker line says more.
import { from } from "../../facts.js";

const SVG = "http://www.w3.org/2000/svg";
const add = (el, tag, set, text = "") => {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(set)) made.setAttribute(name, String(value));
  made.textContent = text;
  el.append(made);
};

function flow(el, { nodes }) {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "-60 -46 120 92");
  nodes.forEach(({ who, count }, i) => {
    const turn = (2 * Math.PI * i) / nodes.length - Math.PI / 2;
    const [x, y] = [42 * Math.cos(turn), 36 * Math.sin(turn)];
    if (count) add(svg, "line", { x1: 0, y1: 0, x2: x, y2: y, "stroke-width": Math.min(4, 0.5 + count / 6) });
    add(svg, "circle", { cx: x, cy: y, r: 2.4, class: count ? "talks" : "" });
    add(svg, "text", { x, y: y < 0 ? y - 4 : y + 7 }, who);
  });
  add(svg, "circle", { r: 9, class: "hub" });
  add(svg, "text", { y: 1.6 }, "hub");
  el.replaceChildren(svg);
}

export const kinds = { flow: { default: flow } };
export default from({ flow: ({ nodes }) => (Array.isArray(nodes) ? [{ kind: "flow" }] : []) });
