// @ts-check
// Which lamps are lit, and how bright. Pure: it knows no page.
import { columns, HIGH } from "./letters.js";

/** The rows of the band that is always there, and of what opens below it. */
export const BAND = 9, MAIN = 17;
/** The rows of one persona, and so many of them have room. */
export const NAME = HIGH + 3, NAMES = 6;
/** The colours of lamps, by their place here. */
export const TONES = ["accent", "spark", "asks", "done", "failed", "text"];
const [ACCENT, SPARK, ASKS, DONE, FAILED, TEXT] = TONES.map((_, i) => i);
/** So long a wave takes, and so long a raid has the display to itself. */
export const WAVE_MS = 1100, RAID_MS = 5000;
/** How long a ring of a message is seen, and how far it goes. */
export const RING_MS = 1500;
const RING = 15;
/** The first row and column of a text have this much room. */
const EDGE = 4;

/** `light` is from 0 to 1. @typedef {{ cols: number, rows: number, light: Float32Array, tone: Uint8Array }} Field */
/** What changes from frame to frame. `from` and `to` are the columns that are seen. `raid` is the age of the raid, `bars` how high each
 * column of a vote is and `heard` how loud it was, the newest first.
 * @typedef {{ now: number, from: number, to: number, raid: number, rings: { x: number, y: number, age: number }[], heard: number[],
 *   bars: number[], used: number[] }} Moving */

/** @param {number} cols @param {number} rows @returns {Field} */
export const field = (cols, rows) => ({ cols, rows, light: new Float32Array(cols * rows), tone: new Uint8Array(cols * rows) });

/** The brighter one is seen. @param {Field} f @param {number} x @param {number} y @param {number} light @param {number} tone */
function lamp(f, x, y, light, tone) {
  if (x < 0 || y < 0 || x >= f.cols || y >= f.rows) return;
  const i = y * f.cols + x;
  if (light <= f.light[i]) return;
  f.light[i] = light;
  f.tone[i] = tone;
}

/** @param {Field} f @param {number[]} letters @param {number} x @param {number} y @param {number} tone @param {number} [size] */
function write(f, letters, x, y, tone, size = 1) {
  letters.forEach((bits, c) => {
    for (let r = 0; r < HIGH; r++) {
      if (bits & (1 << r)) for (let i = 0; i < size * size; i++) lamp(f, x + c * size + (i % size), y + r * size + Math.floor(i / size), 1, tone);
    }
  });
}

/** How many rows this needs. @param {any} props */
export const rowsFor = ({ raid, vote, jobs, cast, bare }) => cast?.length ? cast.length * NAME + 2 : (bare ? 0 : BAND) + (raid || vote?.answers.length || jobs.length > 1 ? MAIN : jobs.length ? HIGH + 1 : 0);

/** @param {Field} f @param {any} props @param {Moving} moving */
export function paint(f, props, moving) {
  f.light.fill(0);
  const { raid, vote, jobs, work, usage, cast, title, tone, bare } = props, { from, to } = moving, top = bare ? 0 : BAND;
  if (cast?.length) return call(f, cast, moving);
  for (const ring of moving.rings) circle(f, ring);
  let left = from + EDGE - 1, right = to - EDGE + 1;
  if (work) {
    // It breathes, and is never dark.
    const breath = 0.6 + 0.4 * Math.sin(moving.now / 420);
    for (let i = 0; i < 25; i++) {
      const x = (i % 5) - 2, y = Math.floor(i / 5) - 2;
      if (Math.hypot(x, y) < 2.4) lamp(f, left + 2 + x, 4 + y, Math.hypot(x, y) < 1.5 ? 0.3 + 0.7 * breath : 0.75 * breath, SPARK);
    }
    left += 7;
  }
  if (title) {
    const letters = columns(title, right - left);
    write(f, letters, left, 1, tone);
    left += letters.length + 3;
  }
  const spent = columns(usage, (right - left) / 2);
  write(f, spent, right - spent.length, 1, TEXT);
  if (spent.length) right -= spent.length + 2;
  hear(f, moving.heard, left, right);
  const others = vote?.answers.length || jobs.length;
  if (raid && (moving.raid < RAID_MS || !others)) return come(f, raid.viewers, moving, top);
  const y = top + 1, middle = Math.round((from + to) / 2), both = vote?.answers.length && jobs.length;
  if (vote?.answers.length) count(f, vote, moving.bars, from + EDGE, (both ? middle : to) - EDGE, y);
  jobs.slice(0, 2).forEach((/** @type {any} */ job, /** @type {number} */ i) => row(f, job, moving.used[i] ?? 0, (both ? middle : from) + EDGE, to - EDGE, y + i * (HIGH + 2)));
}

/** Everybody who can be called. Whoever thinks breathes, and whoever talks is lit, with its voice at both sides of its name.
 * @param {Field} f @param {{ name: string, does: string }[]} cast @param {Moving} moving */
function call(f, cast, { from, to, now, heard }) {
  cast.forEach(({ name, does }, i) => {
    const y = i * NAME + 2, letters = columns(name, to - from - 2 * EDGE), x = Math.round((from + to - letters.length) / 2);
    const light = does === "talks" ? 1 : does === "thinks" ? 0.65 + 0.35 * Math.sin(now / 420) : 0.45;
    letters.forEach((bits, c) => {
      for (let r = 0; r < HIGH; r++) if (bits & (1 << r)) lamp(f, x + c, y + r, light, does === "talks" ? ACCENT : does === "thinks" ? SPARK : TEXT);
    });
    if (does !== "talks") return;
    for (let c = 2; x - 1 - c >= from; c += 2) {
      const high = (heard[c / 2] ?? 0) * 3;
      if (high < 0.15) continue;
      for (let r = 0; r < HIGH; r++) for (const at of [x - 1 - c, x + letters.length + c]) lamp(f, at, y + r, Math.min(1, Math.max(0, high + 0.6 - Math.abs(r - 3))), ACCENT);
    }
  });
}

/** A message spreads as a ring. @param {Field} f @param {{ x: number, y: number, age: number }} ring */
function circle(f, { x, y, age }) {
  const part = age / RING_MS, far = RING * (1 - (1 - part) ** 2), light = 0.85 * (1 - part);
  for (let c = Math.floor(x - far - 1); c <= x + far + 1; c++) {
    for (let r = Math.max(0, Math.floor(y - far - 1)); r <= y + far + 1; r++) {
      const off = Math.abs(Math.hypot(c - x, r - y) - far);
      // Below the band there are things to read, so it is faint there.
      if (off < 1) lamp(f, c, r, light * (1 - off / 2) * (r < BAND ? 1 : 0.35), ACCENT);
    }
  }
}

/** The voice goes from the middle to both sides. @param {Field} f @param {number[]} heard @param {number} from @param {number} to */
function hear(f, heard, from, to) {
  const middle = (from + to - 1) / 2;
  // Every other column is dark, so that each moment stands alone.
  for (let c = from; c < to; c += 2) {
    const loud = heard[Math.floor(Math.abs(c - middle) / 2)] ?? 0;
    if (loud < 0.05) continue;
    const high = loud * 4;
    for (let r = 0; r < BAND; r++) lamp(f, c, r, Math.min(1, Math.max(0, high + 0.6 - Math.abs(r - 4))), ACCENT);
  }
}

/** A wave of light over all lamps, and then how many came. @param {Field} f @param {number} viewers @param {Moving} moving @param {number} top */
function come(f, viewers, { raid: age, from, to }, top) {
  const front = to + 8 - (age / WAVE_MS) * (to - from + 40), letters = columns(`+${viewers}`, (to - from) / 2 - EDGE);
  write(f, letters, Math.round((from + to) / 2 - letters.length), top + 1, DONE, 2);
  for (let r = 0; r < f.rows; r++) {
    for (let c = from; c < to; c++) {
      const behind = c - (front + r / 2), i = r * f.cols + c;
      if (age < WAVE_MS && behind < 0 && r >= top) f.light[i] = 0;
      if (behind >= 0 && behind < 18) lamp(f, c, r, 1 - behind / 18, DONE);
    }
  }
}

/** A column for each answer, beside it what to type for it and how many did.
 * @param {Field} f @param {any} vote @param {number[]} bars @param {number} from @param {number} to @param {number} y */
function count(f, { answers, state }, bars, from, to, y) {
  const high = MAIN - 1, wide = Math.min(44, Math.floor((to - from) / answers.length)), start = Math.round((from + to - wide * answers.length) / 2);
  const most = Math.max(...answers.map((/** @type {any} */ one) => one.count)), thick = Math.max(2, Math.min(9, Math.floor(wide / 4)));
  answers.forEach((/** @type {any} */ one, /** @type {number} */ i) => {
    const x = start + i * wide, tone = state === "done" ? DONE : state === "failed" ? FAILED : ASKS, leads = one.count === most && most > 0;
    const full = (bars[i] ?? 0) * high;
    for (let r = 0; r < high; r++) {
      for (let c = 0; c < thick; c++) lamp(f, x + c, y + high - 1 - r, Math.max(r ? 0.12 : 0.5, Math.min(1, full - r) * (leads ? 1 : 0.6)), tone);
    }
    const room = wide - thick - 4;
    write(f, columns(one.call, room), x + thick + 2, y, tone);
    write(f, columns(short(one.count), room), x + thick + 2, y + high - HIGH, TEXT);
  });
}

/** @param {number} count */
const short = (count) => (count < 1000 ? String(count) : `${Math.floor(count / 1000)}K`);

/** Who is at it, and a row of lamps that fills. @param {Field} f @param {any} job @param {number} used @param {number} from @param {number} to @param {number} y */
function row(f, { who, state, used: known }, used, from, to, y) {
  const tone = state === "done" ? DONE : state === "failed" ? FAILED : ACCENT, name = columns(who, (to - from) * 0.72);
  write(f, name, from, y, tone);
  const start = from + name.length + 3, wide = to - start;
  for (let c = 0; c < wide; c++) {
    for (let r = 2; r < 5; r++) {
      const lit = Math.min(1, Math.max(0, used * wide - c));
      // Without a limit that is known, and after a failure, every other lamp is lit.
      const other = (c + r) % 2 ? 0.12 : state === "failed" ? 0.9 : 0.45;
      lamp(f, start + c, y + r, state === "failed" || (known === null && state === "working") ? other : Math.max(0.12, lit), tone);
    }
  }
}
