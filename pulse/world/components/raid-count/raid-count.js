// @ts-check
// A raid that arrives. Its viewers stream in as points from both sides and line up from the middle outwards, and a number counts them.
// It goes by itself, while the fact stays on stage.
import { from } from "../../facts.js";
import { animate } from "../../kit.js";

/** As long as `raid-count-out` in raid-count.css. */
const LEAVE_MS = 500;
const SHOWN_MS = 7500;
/** So many points have room. In a larger raid, each stands for several. */
const MOST = 60;
/** So many are in a row on each side. */
const SIDE = 15;
/** How long one is on its way, as in raid-count.css, and the most that lies between two and between the first and the last. */
const FLY_MS = 900, APART_MS = 160, ALL_MS = 2200;

/** How many are counted, `ms` after the first of `points` set off. @param {number} before @param {number} viewers @param {number} points @param {number} ms */
export function counted(before, viewers, points, ms) {
  const there = Math.floor((ms - FLY_MS) / apart(points)) + 1;
  return there >= points ? viewers : Math.round(before + ((viewers - before) * Math.max(0, there)) / points);
}
/** @param {number} points */
const apart = (points) => Math.min(APART_MS, ALL_MS / points);

/** @type {WeakMap<HTMLElement, { viewers: number, before: number, points: number, start: number }>} */
const raids = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {Record<string, any>} props */
function raiders(el, { viewers }) {
  const old = raids.get(el);
  if (old?.viewers === viewers) return;
  if (!old) el.append(document.createElement("div"), document.createElement("b"));
  const [field, number] = /** @type {HTMLElement[]} */ ([...el.children]);
  el.style.setProperty("--letters", String(`+${viewers}`.length));
  const there = field.children.length, more = Math.max(0, Math.min(MOST, viewers) - there);
  const mine = { viewers, before: Number(number.textContent) || 0, points: more || 1, start: 0 };
  raids.set(el, mine);
  for (let i = 0; i < more; i++) {
    const at = there + i, point = document.createElement("i"), row = Math.floor(at / (2 * SIDE));
    point.style.setProperty("--side", at % 2 ? "1" : "-1");
    point.style.setProperty("--column", String(Math.floor(at / 2) % SIDE));
    point.style.setProperty("--row", String(row));
    // Spread over the height, and the same each time.
    point.style.setProperty("--from", String(((at * 37) % 100) / 100));
    point.style.animationDelay = `${Math.round(i * apart(more))}ms`;
    field.append(point);
  }
  animate(el, (_, now) => {
    mine.start ||= now;
    const count = counted(mine.before, viewers, mine.points, now - mine.start);
    number.textContent = String(count);
    el.toggleAttribute("data-all", count === viewers);
    return count !== viewers;
  });
}

export const kinds = { raiders: { default: raiders, LEAVE_MS } };

const raid = from({ raid: ({ viewers }) => (viewers > 0 ? [{ kind: "raiders", props: { viewers: Math.floor(viewers) } }] : []) })();

/** Only the newest is told. @returns {import("../../facts.js").Look} */
export default function look() {
  /** How many came with each raid at the last look. @type {Map<string, number>} */
  let known = new Map();
  let id = "", until = 0;
  return (facts, now) => {
    const { drawn } = raid(facts, now);
    for (const one of drawn) {
      const before = known.get(one.id);
      // A snapshot after a lost connection brings the same numbers, and one from before this page is no news.
      if (one.props.viewers !== before && (one.live || before !== undefined)) [id, until] = [one.id, now + SHOWN_MS];
    }
    known = new Map(drawn.map((one) => [one.id, one.props.viewers]));
    const current = now < until ? drawn.filter((one) => one.id === id) : [];
    return { drawn: current, until: current.length ? until : Infinity };
  };
}
