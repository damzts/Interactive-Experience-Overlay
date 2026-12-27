// @ts-check
// Something that hangs from the line on two cords. It goes along with the line, pulls on it, and swings when that moves.
import { animate, place } from "../../kit.js";
import item from "../item.js";
import { unit } from "./line.js";

/** As long as it takes to be pulled up, in the stylesheet. */
export const LEAVE_MS = 400;
/** How fast it swings back, how soon it is over, how much a slope of the line moves it, and how far it goes at most, in radians. */
const SWING = 30, DRAG = 2.4, SLOPE = 0.12, MOST = 0.05;
/** The line shakes a little when it is there. */
const LANDS = 60;

/** Lets `el` hang from the line `on`. Only the first call counts. @param {HTMLElement} el @param {string} on @param {number} weight */
export function hang(el, on, weight) {
  if ("hangs" in el.dataset) return;
  el.dataset.hangs = "";
  let a = 0, va = 0, slope = NaN, held = false;
  animate(el, (dt) => {
    const line = place(on), box = /** @type {HTMLElement | null} */ (el.closest(".component"));
    if (!line || !box) return false;
    const u = unit(box), half = el.offsetWidth / u / 3, x = (el.offsetLeft + el.offsetWidth / 2) / u;
    const holds = !("leaving" in el.dataset), news = holds !== held;
    if (holds) line.hold(el, x, weight);
    else line.free(el);
    if (news && holds && "live" in el.dataset) line.touch(x, LANDS);
    held = holds;
    const [, left] = line.at(x - half), [, right] = line.at(x + half);
    if (!Number.isNaN(slope)) va += (right - left - slope) * SLOPE;
    slope = right - left;
    va -= dt * (SWING * a + DRAG * va);
    a = Math.min(MOST, Math.max(-MOST, a + dt * va));
    const swings = Math.abs(va) + Math.abs(a) > 0.004;
    if (!swings) [a, va] = [0, 0];
    // Below the lowest of it, so that the line never goes over the words.
    el.style.translate = `0 ${(u * Math.max(left, right, line.at(x)[1])).toFixed(1)}px`;
    el.style.rotate = `${a.toFixed(4)}rad`;
    // The line has already moved in this frame, so it needs another one to feel that.
    return swings || news;
  }, () => place(on)?.free(el));
}

/** `low` is how much lower than the others it hangs, from 0 to 1. @param {HTMLElement} el @param {Record<string, any>} props */
export default function hung(el, props) {
  item(el, props);
  el.style.setProperty("--low", String(props.low ?? 0));
  hang(el, String(props.on), 200 + 300 * (props.low ?? 0));
}
