// @ts-check
// A line that swings in the middle as loud as the voice is now. How loud it was travels to both ends, and gets less on the way. While
// nobody talks it is not seen.
import { animate, offer } from "../../kit.js";

/** As long as the fade in voice-wave.css. */
export const LEAVE_MS = 400;
const SPOTS = 160, WIDE = 400, HIGH = 40, MOST = HIGH / 2 - 3;
/** From the middle to an end, and how many waves are on that way. */
const TRAVEL_MS = 650, WAVES = 5;
/** The two halves meet in a curve so wide, not in a point. */
const ROUND = 0.07;
/** The push of a loud voice in a second, and how fast the line follows it up and down. */
const LOUD = 1500, UP = 30, DOWN = 9;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function wave(el, { nth, color }) {
  el.dataset.nth = String(nth);
  if (color) el.style.setProperty("--skin", color);
  else el.style.removeProperty("--skin");
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="0 0 ${WIDE} ${HIGH}" preserveAspectRatio="none"><path/><path/><path/></svg>`;
  const paths = /** @type {Element[]} */ ([...el.querySelectorAll("path")]);
  /** How loud it was and when, the newest first. @type {[number, number][]} */
  let heard = [];
  let pushed = 0, level = 0;
  offer(el, "voice-wave", { at: (x) => [x, 0], touch: (_, force) => { pushed += Math.abs(force); } });

  animate(el, (dt, now) => {
    const loud = dt ? Math.min(1, pushed / dt / LOUD) : 0;
    pushed = 0;
    level += (loud - level) * (1 - Math.exp(-(loud > level ? UP : DOWN) * dt));
    if (level < 0.01) level = 0;
    heard = [[now, level], ...heard.filter(([when]) => now - when < TRAVEL_MS + 100)];
    const busy = heard.some(([, high]) => high > 0);
    if (!busy) heard = [];
    /** From the middle, which is 0, to an end, which is 1. */
    const half = Array.from({ length: SPOTS / 2 + 1 }, (_, i) => (2 * i) / SPOTS);
    let before = 0;
    const swings = half.map((out) => {
      while (before < heard.length - 1 && now - heard[before][0] < out * TRAVEL_MS) before++;
      return (heard[before]?.[1] ?? 0) * (1 - out) ** 0.7;
    });
    /** @param {number} part @param {number} waves @param {number} ms */
    const line = (part, waves, ms) => `M${Array.from({ length: SPOTS + 1 }, (_, i) => {
      const spot = Math.abs(i - SPOTS / 2), high = part * MOST * swings[spot] * Math.cos(2 * Math.PI * waves * Math.hypot(half[spot], ROUND) - now / ms);
      return `${((i * WIDE) / SPOTS).toFixed(1)} ${(HIGH / 2 + high).toFixed(2)}`;
    }).join("L")}`;
    el.toggleAttribute("data-heard", busy);
    // The dark one is below the line, and the last is a fainter one beside it.
    const first = line(1, WAVES, 60);
    [first, first, line(0.7, WAVES - 1.5, 85)].forEach((d, i) => paths[i].setAttribute("d", d));
    return busy;
  });
}
