// A message of chat, or somebody of a raid. It lands on the place in `on`, and on the line if that is full or gone. It hops when it stands for a newer
// message, and turns to whoever talks. In a flock they come in turn, and whoever finds no room on
// the line flies by. In the wind it turns its beak to it and ducks. It flies off at its end.
import { air, animate, place, voice, width } from "../../kit.js";

/** How long world.js leaves it on the page after its end. */
export const LEAVE_MS = 1500;
const HOME = "line", WEIGHT = 48, LANDING = 26, TURN_MS = 90, LATE_MS = 600, LEANS = 20;
/** Where it sits when there is no such place: at the top of the sky. @type {import("../../kit.js").Place} */
const NOWHERE = { at: (x) => [x, 9], ends: () => [9, 59], seat: () => 9 + Math.random() * 50, hold() {}, free() {}, touch() {} };
const SITTING = `<path d="M-3.3 1.7 L-1.7 -0.9 C-1.3 -1.9 -0.6 -2.6 0 -3.1 C0.2 -3.8 0.8 -4.2 1.4 -4.1 C2 -4 2.4 -3.6 2.4 -3.1 L3.2 -2.7 L2.3 -2.5 C2.4 -1.5 1.8 -0.4 0.6 -0.1 C-0.2 0.1 -1 0 -1.5 0.1 Z"/>
  <path d="M-2.2 0 C-1.8 -1.5 -0.7 -2.4 0.6 -2.3 C0.7 -1.3 -0.4 -0.4 -2.2 0 Z" stroke-width="0.22"/><circle fill="var(--rim)" stroke="none" cx="1.55" cy="-3.2" r="0.27"/>`;
const FLYING = `<path d="M-3.9 -1.3 L-1.9 -1.9 C-0.6 -2.9 1 -3 1.9 -2.9 C2.5 -3 3 -2.7 3.1 -2.3 L3.9 -2 L3 -1.8 C2.2 -1 0 -0.7 -1.7 -1.2 L-3.7 -0.5 Z"/>
  <circle fill="var(--rim)" stroke="none" cx="2.4" cy="-2.4" r="0.24"/><g><path d="M1.1 -2 C0.5 -4.3 -0.9 -6.2 -2.9 -7.1 C-2.7 -5 -2.2 -3.3 -1.3 -1.8 Z"/></g>`;

/** Tells a bird what it stands for, and where. @type {WeakMap<HTMLElement, (on: string, message: unknown) => void>} */
const birds = new WeakMap();

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function bird(el, props) {
  if (!birds.has(el)) birds.set(el, hatch(el, String(props.on), props.message, props.turn));
  birds.get(el)?.(String(props.on), props.message);
}

/** @param {HTMLElement} el @param {string} on @param {unknown} message @param {number} [turn] */
function hatch(el, on, message, turn) {
  el.innerHTML = `<svg viewBox="0 0 100 100"><g fill="var(--bird)" stroke="var(--rim)" stroke-width="0.4" stroke-linejoin="round" paint-order="stroke">
    <g>${SITTING}</g><g>${FLYING}</g></g></svg>`;
  const body = /** @type {SVGGElement} */ (el.querySelector("g"));
  const [sitting, flying] = /** @type {any} */ (body.children);
  const wing = flying.lastElementChild;
  const size = 0.92 + Math.random() * 0.16;
  const late = Math.random() * LATE_MS;
  let x = -10, y = 10 + Math.random() * 12, dir = 1, along = 0, leaving = false;
  /** @type {import("../../kit.js").Place | null} */
  let perch = null;
  /** The way from where it was to its perch, or out of the picture. @type {{ from: number, ms: number, x: number, y: number, arc: number } | null} */
  let flight = null;
  const fly = (/** @type {number} */ ms, /** @type {number} */ arc) => (flight = { from: 0, ms, x, y, arc });

  /** Where it was refused a seat. @type {import("../../kit.js").Place | null} */
  let full = null;
  let passes = false;
  /** Takes a seat on the first place that has one. */
  function sit() {
    for (const to of [place(on), place(HOME), NOWHERE]) {
      if (!to || to === full) continue;
      if (to === perch) return;
      passes = to === NOWHERE && turn !== undefined && full !== null;
      const spot = to.seat(el, turn !== undefined);
      if (spot === null) {
        full = to;
        continue;
      }
      perch?.free(el);
      [perch, along] = [to, spot];
      return;
    }
  }

  /** @param {import("../../kit.js").Place} to @returns {[number, number]} */
  const goal = (to) => (passes ? [width() * 0.6, -12] : to.at(along));

  animate(el, (_, now) => {
    if ("leaving" in el.dataset !== leaving) {
      leaving = !leaving;
      fly(LEAVE_MS, leaving ? 2 : 9);
      perch?.free(el);
      if (!leaving) perch = null;
    }
    const was = perch;
    if (!leaving) sit();
    const to = perch ?? NOWHERE;
    if (was !== to && !leaving) {
      // The first time it flies in, unless the page was opened later. It moves if its place comes or goes.
      if (was ? was !== NOWHERE : "live" in el.dataset) fly(passes ? 2400 : was ? 750 : 900, passes ? -16 : was ? 7 : 9);
      else if (!flight) to.hold(el, along, WEIGHT);
    }
    if (!flight) {
      [x, y] = goal(to);
    } else {
      flight.from ||= leaving ? now : now + (turn ?? 0) * TURN_MS;
      const k = Math.min(1, Math.max(0, now - flight.from) / flight.ms), eased = k * k * (3 - 2 * k);
      const [tx, ty] = leaving ? [flight.x - 45, -12] : goal(to);
      const nx = flight.x + (tx - flight.x) * eased;
      y = flight.y + (ty - flight.y) * eased - Math.sin(Math.PI * k) * flight.arc;
      if (!leaving) y = Math.max(y, Math.min(3.5, ty));
      if (nx !== x) dir = nx > x ? 1 : -1;
      x = nx;
      if (k === 1) {
        flight = null;
        if (!leaving) {
          to.hold(el, along, WEIGHT);
          to.touch(along, LANDING);
          dir = Math.random() < 0.67 ? 1 : -1;
        }
      }
    }
    // One after the other they turn to whoever talks.
    if (!flight && voice.from !== null && now - voice.at > late) dir = voice.from > x ? 1 : -1;
    const wind = flight ? 0 : air("wind");
    // The wind comes from the right, and one after the other they face it.
    if (voice.from === null && wind * LATE_MS > late) dir = 1;
    const lean = dir * wind * (LEANS + 4 * Math.sin(now / 90 + late));
    body.setAttribute("transform", `translate(${x.toFixed(2)} ${(y - 0.15).toFixed(2)}) scale(${(dir * size).toFixed(3)} ${size.toFixed(3)}) rotate(${lean.toFixed(1)})`);
    sitting.setAttribute("display", flight ? "none" : "");
    flying.setAttribute("display", flight ? "" : "none");
    if (flight) wing.setAttribute("transform", `translate(0 -1.9) scale(1 ${Math.sin(now / 42).toFixed(2)}) translate(0 1.9)`);
    return flight !== null;
  });
  return (/** @type {string} */ to, /** @type {unknown} */ newer) => {
    if (to !== on) [on, full] = [to, null];
    if (newer === message) return;
    message = newer;
    // Whoever flew by comes again.
    if (passes) [x, y, perch, full, passes] = [-10, 16, null, null, false];
    else if (!flight) fly(500, 5);
  };
}
