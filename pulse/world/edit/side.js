// @ts-check
// The settings at the right: of the component that is picked, or of the view, and what is on that, the front first.
import { TEXT } from "./model.js";

/** @typedef {import("./model.js").State} State */
/** @typedef {import("./model.js").Listed} Listed */
/** @typedef {{ pick: (name: string | null) => void, text: (name: string, text: number) => void, move: (name: string, way: 1 | -1) => void, remove: (name: string) => void,
 * copy: (name: string, to: string) => void, sound: (is: boolean) => void, canvas: (canvas: [number, number]) => void, drop: () => void, number: (name: string, side: string, n: number) => void }} Say */

/** @param {string} tag @param {Record<string, any>} set @param {...(Node | string)} inside @returns {any} */
export function make(tag, set = {}, ...inside) {
  const el = document.createElement(tag);
  for (const [name, value] of Object.entries(set)) name in el ? Object.assign(el, { [name]: value }) : el.setAttribute(name, value);
  el.append(...inside);
  return el;
}
const button = (/** @type {string} */ text, /** @type {() => void} */ onclick, set = {}) => make("button", { onclick, ...set }, text);
const row = (/** @type {(Node | string)[]} */ ...all) => make("div", { className: "row" }, ...all);

/** @param {string} label @param {number} value @param {(n: number) => void} say @param {Record<string, any>} [set] */
function number(label, value, say, set = {}) {
  const input = make("input", { type: "number", value: String(Math.round(value * 100) / 100), ...set });
  input.addEventListener("change", () => { if (input.value !== "" && input.checkValidity()) say(input.valueAsNumber); else input.value = String(value); });
  return make("label", {}, `${label} `, input);
}

/** @param {HTMLElement} home @param {State} state @param {string} name Of the view. @param {string | null} picked @param {Listed[]} all @param {Say} say */
export function side(home, state, name, picked, all, say) {
  const view = state.views.find((one) => one.name === name), one = view?.components.find((other) => other.name === picked);
  if (!view) return home.replaceChildren(make("p", {}, "There is no view yet. Make one with New view."));
  /** @type {Node[]} */
  const parts = [];
  if (one) {
    const lacks = all.find((other) => other.name === one.name)?.lacks ?? [], others = state.views.filter((other) => other !== view);
    parts.push(make("h2", {}, one.name));
    if (lacks.length) parts.push(make("p", { className: "lacks" }, `Empty on a stream until ${lacks.map((table) => `[${table}]`).join(" or ")} is on in pulse.toml.`));
    if (one.at) {
      const text = (/** @type {number} */ by) => () => say.text(one.name, Math.round(Math.min(TEXT.most, Math.max(TEXT.least, one.text + by)) * 10) / 10);
      parts.push(row("Text", button("−", text(-0.1), { title: "Smaller" }), make("output", {}, `${Math.round(one.text * 100)}%`), button("+", text(0.1), { title: "Larger" })));
    } else parts.push(make("p", {}, "It fills the canvas, so it cannot be moved."));
    parts.push(row("Layer", button("Forward", () => say.move(one.name, 1)), button("Back", () => say.move(one.name, -1))));
    if (others.length) {
      const to = make("select", { "aria-label": "Copy to view" }, make("option", { value: "" }, "Copy to…"), ...others.map((other) => make("option", { value: other.name }, other.name)));
      to.addEventListener("change", () => { if (to.value) say.copy(one.name, to.value); });
      parts.push(row(to));
    }
    parts.push(row(button("Remove", () => say.remove(one.name), { title: "Delete" })));
    if (one.at) {
      const at = /** @type {Record<string, number>} */ (/** @type {unknown} */ (one.at));
      parts.push(make("details", {}, make("summary", {}, "Numbers, in percent"), ...["x", "y", "width", "height"].map((which) => number(which, at[which], (n) => say.number(one.name, which, n), { step: "any" }))));
    }
  } else {
    const address = `${location.origin}/${view === state.views[0] ? "" : `?view=${view.name}`}`;
    const copy = button("Copy", async () => { await navigator.clipboard.writeText(address); copy.textContent = "Copied"; });
    const sound = make("input", { type: "checkbox", checked: view.sound });
    sound.addEventListener("change", () => say.sound(sound.checked));
    const side = (/** @type {0 | 1} */ i) => (/** @type {number} */ n) => say.canvas(i ? [view.canvas[0], n] : [n, view.canvas[1]]);
    const range = { min: 100, max: 8000, step: 1 };
    parts.push(make("h2", {}, `View ${view.name}`), make("p", {}, "Browser Source in OBS, with this address and the size of the canvas:"), row(make("code", {}, address), copy),
      row(number("Width", view.canvas[0], side(0), range), number("Height", view.canvas[1], side(1), range)),
      make("label", { className: "row" }, sound, "Plays the voices of the personas. If two sources in OBS do, you hear them twice."),
      row(button("Delete this view", say.drop)));
  }
  const layers = [...view.components].reverse().map((other) => {
    const pick = button(other.name, () => say.pick(other.name));
    if (other.name === picked) pick.setAttribute("aria-current", "true");
    return make("li", {}, pick);
  });
  parts.push(make("h3", {}, "On this view, the front first"), layers.length ? make("ol", {}, ...layers) : make("p", {}, "Nothing yet. Click a component at the left."));
  // What was open stays so.
  const open = Boolean(home.querySelector("details[open]"));
  home.replaceChildren(...parts);
  home.querySelector("details")?.toggleAttribute("open", open);
}
