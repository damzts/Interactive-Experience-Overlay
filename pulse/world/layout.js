// @ts-check
// Where a component is, and how large its unit is there. All sizes in a stylesheet are in that unit, --u.

/** What the hub says of each component and of each view.
 * @typedef {{ x: number, y: number, width: number, height: number }} At In percent of the canvas.
 * @typedef {{ name: string, size: { width: number, height: number } | null, scales: boolean, set?: string, draw?: Record<string, any> }} Listed
 * @typedef {{ name: string, at: At | null, text: number }} Placed
 * @typedef {{ name: string, canvas: [number, number], sound: boolean, components: Placed[] }} View
 * @typedef {{ build: string, components: Listed[], views: View[] }} Layout */

/** How wide a wide canvas is, in hundredths of its height. */
const WIDE = 1920 / 10.8;

/** The view with this name. Without a name it is the first. @param {Layout} layout @param {string | null} name */
export const viewOf = ({ views }, name) => (name === null ? views[0] : views.find((view) => view.name === name));

/** One that scales is a picture that fits into its box. On a wide canvas, in its own size, the unit is one hundredth of the height, and so
 * it is for what fills the canvas. What does not scale has letters of one size, however large its box is. If it is the whole page, a
 * larger height makes them larger.
 * @param {Listed} one @param {Placed} placed @param {boolean} [isAlone] @returns {Record<string, string>} */
export function styleOf({ size, scales }, { at, text }, isAlone) {
  if (!size || !at) return { left: "", top: "", width: "", height: "", "--u": "" };
  const u = scales ? `min(${at.width}vw / ${(size.width / 100) * WIDE}, ${at.height}vh / ${size.height})` : isAlone ? `100vh / ${size.height}` : "1vmin";
  return { left: `${at.x}%`, top: `${at.y}%`, width: `${at.width}%`, height: `${at.height}%`, "--u": `calc(${u} * ${text})` };
}

/** The whole page for one component, at its own address. @param {Listed} one @returns {View} */
export function alone(one) {
  const at = one.size && { x: 0, y: 0, width: 100, height: 100 };
  return { name: one.name, canvas: [1920, 1080], sound: one.name === "persona", components: [{ name: one.name, at, text: 1 }] };
}
