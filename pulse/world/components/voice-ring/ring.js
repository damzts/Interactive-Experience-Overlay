// @ts-check
// A circle as large as the voice is loud, with an edge that is not quite round. When the voice rises, a ring leaves it and fades.
import { animate, offer } from "../../kit.js";

/** As long as the fade in voice-ring.css. */
export const LEAVE_MS = 400;
/** Of a picture of 200: how large it is in a silence, how much a loud voice adds, how far its edge waves, and how far a ring goes. */
const REST = 34, GROWS = 24, WAVES = 3.5, FAR = 96;
/** So many rings at once, for so long, and so long from one to the next. */
export const RINGS = 4;
const RING_MS = 1100, APART_MS = 260;
/** The push of a loud voice in a second. How fast the circle follows it up and down, and how much of a rise brings a ring. */
const LOUD = 1500, UP = 30, DOWN = 7, RISE = 0.1;
const SPOTS = 72;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function ring(el, { nth, color }) {
  el.dataset.nth = String(nth);
  if (color) el.style.setProperty("--skin", color);
  else el.style.removeProperty("--skin");
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="-100 -100 200 200">${"<circle/>".repeat(RINGS)}<path/></svg>`;
  const path = /** @type {Element} */ (el.querySelector("path")), circles = [...el.querySelectorAll("circle")];
  /** Since when each ring is on its way, and how large it was. */
  const rings = circles.map(() => ({ since: -Infinity, r: REST }));
  let pushed = 0, level = 0, low = 0, sent = -Infinity;
  offer(el, "voice-ring", { at: (x) => [x, 0], touch: (_, force) => { pushed += Math.abs(force); } });

  animate(el, (dt, now) => {
    const loud = dt ? Math.min(1, pushed / dt / LOUD) : 0;
    pushed = 0;
    level += (loud - level) * (1 - Math.exp(-(loud > level ? UP : DOWN) * dt));
    if (level < 0.01) level = 0;
    low = Math.min(low, level);
    const r = REST + GROWS * level;
    if (level - low > RISE && now - sent > APART_MS) {
      const oldest = rings.reduce((first, one) => (one.since < first.since ? one : first));
      Object.assign(oldest, { since: now, r });
      [sent, low] = [now, level];
    }
    let busy = level > 0;
    rings.forEach((one, i) => {
      const age = Math.min(1, (now - one.since) / RING_MS);
      busy ||= age < 1;
      circles[i].setAttribute("r", (one.r + (FAR - one.r) * (1 - (1 - age) ** 2)).toFixed(1));
      circles[i].setAttribute("opacity", (0.85 * (1 - age)).toFixed(3));
    });
    el.toggleAttribute("data-heard", busy);
    path.setAttribute("d", `M${Array.from({ length: SPOTS }, (_, i) => {
      const turn = (2 * Math.PI * i) / SPOTS;
      const far = r + WAVES * level * (Math.sin(3 * turn + now / 170) + 0.7 * Math.sin(5 * turn - now / 110));
      return `${(far * Math.sin(turn)).toFixed(2)} ${(-far * Math.cos(turn)).toFixed(2)}`;
    }).join("L")}Z`);
    return busy;
  });
}
