// Something that happens in the world. It finds the file in effects/ by its name, and tells it from frame to frame how
// strong it is and what has just happened. That file has a default function that gets the element to draw in and returns
// `draw(Now)`. If it has a `SKY`, that is the background of the top of the picture, and if it has an `AIR`, that is what it does to the
// air at its strongest. The air is the same on every page, also where the effect is not seen.
// One that is made of the owner's pictures has no file there. pictures.js draws it.
import { animate, happened, report, setAir, width } from "../kit.js";
import pictures from "./pictures.js";

/** How long world.js leaves it on the page after its end. */
export const LEAVE_MS = 900;
/** It comes from the right, crosses the whole picture once, and draws back to the top fifth. */
const COMES_MS = 900, CROSSES_MS = 1700, HIGH_MS = 6000, SINKS_MS = 2500;

/** @typedef {object} Now
 * @property {number} strength From 0 to 1. At 0 nothing of it is seen.
 * @property {number} low How far down it reaches: 1 is the top two fifths of the picture.
 * @property {number | null} front Where it crosses the picture now, from the right to the left.
 * @property {number} burst 1 when something happens on the stage, and then less and less.
 * @property {number | null} size How many people, gifts or months are behind it, if that is known. It may grow at any time.
 * @property {number} dt Seconds since the last frame.
 * @property {number} now Milliseconds.
 * @typedef {(now: Now) => boolean} Draw True while it goes on by itself. If not, it is called at the next change. */

const ease = (/** @type {number} */ k) => Math.min(1, Math.max(0, k)) ** 2 * (3 - 2 * Math.min(1, Math.max(0, k)));

/** Those that are made of pictures, by name. @type {Map<string, import("./pictures.js").Pictures>} */
let pictured = new Map();
/** What the hub says of them. @param {Record<string, import("./pictures.js").Pictures> | null} all */
export const know = (all) => void (pictured = new Map(Object.entries(all ?? {})));

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function effect(el, props) {
  const name = String(props.effect);
  el.dataset.size = props.size ?? "";
  if (el.dataset.effect === name) return;
  el.dataset.effect = name;
  el.replaceChildren(document.createElement("i"));
  const own = pictured.get(name);
  const file = own ? Promise.resolve({ default: pictures(own) }) : /^[a-z]+$/.test(name) ? import(`../effects/${name}.js`) : Promise.reject(new Error("bad name"));
  const seen = !el.closest("[hidden]");
  file.then((made) => (seen || made.AIR) && run(el, made.SKY ?? "none", seen ? made.default(el) : null, made.AIR ?? {})).catch((e) => report(`no effect ${name}: ${e}`));
}

/** Without a `draw` nobody sees it. @param {HTMLElement} el @param {string} background @param {Draw | null} draw @param {Record<string, number>} air */
function run(el, background, draw, air) {
  const sky = /** @type {HTMLElement} */ (el.querySelector("i"));
  sky.style.background = background;
  // A page that was opened later shows it as it is by then.
  const start = "live" in el.dataset ? performance.now() : -Infinity;
  let ends = 0, burst = 0, seen = -1;
  animate(el, (dt, now) => {
    const age = now - start;
    ends = "leaving" in el.dataset ? ends || now : 0;
    // It is over a little before the element goes.
    const strength = ease(age / COMES_MS) * (ends ? 1 - ease((now - ends) / (LEAVE_MS - 150)) : 1);
    const low = 1 - 0.5 * ease((age - HIGH_MS) / SINKS_MS);
    const front = age < CROSSES_MS ? width() + 17 - (age / CROSSES_MS) * (width() + 62) : null;
    burst = happened() !== seen ? 1 : burst * Math.exp(-1.7 * dt);
    if (burst < 0.02) burst = 0;
    seen = happened();
    sky.style.opacity = String(strength);
    sky.style.transform = `scaleY(${low})`;
    const goes = draw?.({ strength, low, front, burst, size: el.dataset.size ? Number(el.dataset.size) : null, dt, now });
    const felt = setAir(el, air, strength);
    return goes || felt || age < (draw ? HIGH_MS + SINKS_MS : COMES_MS) || (ends > 0 && strength > 0);
  }, () => {
    draw?.({ strength: 0, low: 0.5, front: null, burst: 0, size: null, dt: 0, now: performance.now() });
    setAir(el, air, 0);
  });
}
