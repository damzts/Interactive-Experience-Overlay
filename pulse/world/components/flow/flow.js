// The hub itself: { nodes: [{ who, count }] }. A thicker line says more.
import { from } from "../../facts.js";

const SVG = "http://www.w3.org/2000/svg";
const add = (el, tag, set, text = "") => {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(set)) made.setAttribute(name, String(value));
  made.textContent = text;
  el.append(made);
};

/** A longer one would leave the picture. */
const LETTERS = 12;

/** Where the dot of each one is, and its name. They go around the hub in even steps down and up again, and the names grow away from it,
 * so each has a line of its own. Only right above and below the hub one is in the middle.
 * @param {string[]} names */
export const ring = (names) => names.map((who, i) => {
  const way = (2 * i) / names.length, side = Math.sign(way % 1 && 1 - way);
  const y = 38 - 76 * Math.abs(1 - way), x = side * 28 * Math.sqrt(1 - (y / 38) ** 2);
  const name = who.length > LETTERS ? `${who.slice(0, LETTERS - 1)}…` : who;
  return { x, y, name, at: [x + 3.6 * side, y + (side ? 1.5 : y < 0 ? -4 : 6.4)], anchor: ["end", "middle", "start"][side + 1] };
});

function flow(el, { nodes }) {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "-60 -46 120 92");
  ring(nodes.map(({ who }) => String(who))).forEach(({ x, y, name, at, anchor }, i) => {
    const { count } = nodes[i];
    if (count) add(svg, "line", { x1: 0, y1: 0, x2: x, y2: y, "stroke-width": Math.min(4, 0.5 + count / 6) });
    add(svg, "circle", { cx: x, cy: y, r: 2.4, class: count ? "talks" : "" });
    add(svg, "text", { x: at[0], y: at[1], "text-anchor": anchor }, name);
  });
  add(svg, "circle", { r: 9, class: "hub" });
  add(svg, "text", { y: 1.6, "text-anchor": "middle" }, "hub");
  el.replaceChildren(svg);
}

export const kinds = { flow: { default: flow } };
export default from({ flow: ({ nodes }) => (Array.isArray(nodes) ? [{ kind: "flow" }] : []) });
