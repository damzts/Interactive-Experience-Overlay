// @ts-check
// How a box follows the mouse: it is moved or pulled at an edge, and stops at the edges and in the middle of the canvas and of the others.

/** @typedef {import("../layout.js").At} At */
/** Which edges are pulled. Nothing means that the box is moved. @typedef {{ x: -1 | 0 | 1, y: -1 | 0 | 1 }} Pull */
/** Lines to stop at, in percent. @typedef {{ x: number[], y: number[] }} Lines */

/** @param {(At | null)[]} others @returns {Lines} */
export const linesOf = (others) => ({
  x: [0, 50, 100, ...others.flatMap((at) => (at ? [at.x, at.x + at.width / 2, at.x + at.width] : []))],
  y: [0, 50, 100, ...others.flatMap((at) => (at ? [at.y, at.y + at.height / 2, at.y + at.height] : []))],
});

/** The way from one of `spots` to the nearest line, if one is within reach. @param {number[]} spots @param {number[]} lines @param {number} reach */
function nearest(spots, lines, reach) {
  let best = { by: 0, line: /** @type {number | null} */ (null) }, far = reach;
  for (const spot of spots) for (const line of lines) if (Math.abs(line - spot) < far) [far, best] = [Math.abs(line - spot), { by: line - spot, line }];
  return best;
}

/** Where the box is, and at which lines it has stopped. `dx` and `dy` are the way of the mouse, and `reach` is how near a line pulls, all in percent.
 * With `keeps` it keeps its shape. @param {At} from @param {Pull | null} pull @param {{ dx: number, dy: number, reach: { x: number, y: number }, lines: Lines, keeps: boolean }} how
 * @returns {{ at: At, x: number | null, y: number | null }} */
export function dragged(from, pull, { dx, dy, reach, lines, keeps }) {
  if (!pull) {
    const [x, y] = [from.x + dx, from.y + dy];
    const [a, b] = [nearest([x, x + from.width / 2, x + from.width], lines.x, reach.x), nearest([y, y + from.height / 2, y + from.height], lines.y, reach.y)];
    return { at: { ...from, x: x + a.by, y: y + b.by }, x: a.line, y: b.line };
  }
  /** The edge on this side, where the mouse has it. */
  const edge = (/** @type {number} */ side, /** @type {number} */ start, /** @type {number} */ size, /** @type {number} */ by) => (side < 0 ? start : start + size) + by;
  let a = { by: 0, line: /** @type {number | null} */ (null) }, b = a;
  if (pull.x) a = nearest([edge(pull.x, from.x, from.width, dx)], lines.x, reach.x);
  if (pull.y) b = nearest([edge(pull.y, from.y, from.height, dy)], lines.y, reach.y);
  let width = Math.max(1, from.width + pull.x * (dx + a.by)), height = Math.max(1, from.height + pull.y * (dy + b.by));
  if (keeps && pull.x && pull.y) {
    // The side that has gone farther leads, unless only the other one has stopped at a line.
    const [w, h] = [width / from.width, height / from.height], k = a.line !== null && b.line === null ? w : b.line !== null && a.line === null ? h : Math.max(w, h);
    [width, height] = [from.width * k, from.height * k];
    if (k !== w) a = { by: 0, line: null };
    if (k !== h) b = { by: 0, line: null };
  }
  const at = { x: pull.x < 0 ? from.x + from.width - width : from.x, y: pull.y < 0 ? from.y + from.height - height : from.y, width, height };
  return { at, x: a.line, y: b.line };
}
