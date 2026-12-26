// What is on the street for some counts. Nothing is left to chance: the same counts always give the same street on a canvas of the same
// shape, and whatever a count has brought stays when it goes up.
import { HOME, HOUSES, ROW } from "./houses.js";

/** From the edge to the first house, and between two. There is room for a lamp in every other gap. */
const EDGE = 0.7, GAPS = [0.55, 1.9];
/** Wider than any canvas. A page that is not shown has no size, and what is worked out from that may have no end. */
const MOST = 150;
/** A house for so many things that happened, and a lamp for so many followers. */
const HOUSE_FOR = 2, LAMP_FOR = 3;
/** The first windows of the houses light up before the second ones of those that were built so many houses earlier. */
const APART = 3;

/** Where the houses stand on a street that is so wide, and the lamps. @param {number} width */
export function layout(width) {
  const lots = [];
  for (let i = 0, x = EDGE; ; i++) {
    const name = /** @type {keyof typeof HOUSES} */ (i === HOME ? "home" : ROW[i % ROW.length]), one = HOUSES[name];
    if (i > HOME && (i === MOST || !(x + one.w <= width - EDGE))) break;
    const roof = one.top ? /** @type {"flag" | "vane"} */ (i % 2 ? "vane" : "flag") : undefined;
    lots.push({ name, x, w: one.w, flip: i !== HOME && i % 3 === 1, roof });
    x += one.w + GAPS[i % 2];
  }
  // What is left over goes between them, so that the last one is at the other edge.
  const last = lots[lots.length - 1], wider = (width - EDGE - last.x - last.w) / (lots.length - 1);
  lots.forEach((lot, i) => (lot.x += i * wider));
  const lamps = lots.slice(1).flatMap((lot, i) => (i % 2 ? [(lots[i].x + lots[i].w + lot.x) / 2] : []));
  return { lots, lamps };
}

/** How many of `spots` a count takes up. Most stand for one. The later ones stand for several, because an evening may bring any
 * number, and nothing may go out when more comes. @param {number} count @param {number} spots */
export function taken(count, spots) {
  const most = Math.ceil(spots * 0.6), more = Math.ceil((spots - most) / 2);
  let left = count, all = 0;
  for (const [here, each] of [[most, 1], [more, 5], [spots - most - more, 25]]) {
    const now = Math.min(here, Math.floor(left / each));
    all += now;
    left -= now * each;
    if (now < here) break;
  }
  return all;
}

/** From here on is the right end, in parts of the street. A persona usually stands in front of it, so it fills up later. */
const END = 0.75, LATER = 0.35;

/** The numbers below `n`, so that the first few of them are already all over the street. @param {number} n */
function spread(n) {
  const turn = (/** @type {number} */ i) => ((i * 0.618034) % 1) + (i > n * END ? LATER : 0);
  return Array.from({ length: n }, (_, i) => i).sort((a, b) => turn(a) - turn(b));
}

/** The ids of what is there. @param {Record<string, unknown>} counts @param {ReturnType<typeof layout>} street @returns {Set<string>} */
export function plan(counts, { lots, lamps }) {
  const many = (/** @type {string} */ name) => Math.max(0, Math.floor(Number(counts[name])) || 0);
  // The home first, because somebody lives there from the start.
  const order = [HOME, ...spread(lots.length).filter((at) => at !== HOME)];
  const roof = (/** @type {string} */ kind) => order.flatMap((at, rank) => (lots[at].roof === kind ? [{ id: `${kind}-${at}`, rank }] : []));
  const stacks = order.flatMap((at, rank) => (HOUSES[lots[at].name].stack ? [{ id: `stack-${at}`, rank }] : []));
  const panes = order.flatMap((at, rank) => HOUSES[lots[at].name].panes.map((_, i) => ({ id: `pane-${at}-${i}`, rank, turn: rank + i * APART })));
  panes.sort((a, b) => a.turn - b.turn);

  const first = (/** @type {{ id: string, rank: number }[]} */ all, /** @type {number} */ count) => all.slice(0, taken(count, all.length));
  const [subs, follows, raids, jobs, votes] = ["subs", "follows", "raids", "jobs", "votes"].map(many);
  const there = [...first(panes, subs), ...first(roof("flag"), raids), ...first(stacks, jobs), ...first(roof("vane"), votes)];
  const begins = 3 + Math.round(lots.length / 8), happened = subs + follows + raids + jobs + votes;
  const built = Math.max(begins + taken(happened / HOUSE_FOR, lots.length - begins), ...there.map(({ rank }) => rank + 1));
  const lit = spread(lamps.length).slice(0, taken(Math.ceil(follows / LAMP_FOR), lamps.length));
  return new Set([...order.slice(0, built).map((at) => `house-${at}`), ...there.map(({ id }) => id), ...lit.map((i) => `lamp-${i}`)]);
}
