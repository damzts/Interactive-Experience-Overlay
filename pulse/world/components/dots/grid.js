// @ts-check
// The lamps on a canvas. Each goes on and off a little slowly, and only one that has changed is drawn again.
import { air, animate, offer, wake } from "../../kit.js";
import { BAND, field, MAIN, paint, RAID_MS, RING_MS, rowsFor, TONES } from "./paint.js";

const ROWS = BAND + MAIN, FEWEST = 104, LEVELS = 16;
/** How far apart two lamps are, in heights of a letter, and how much of the width is seen in a silence. */
const APART = 0.29, NARROW = 0.42;
/** The loudness moves on so often. The voice shakes a place with this much in a second, see kinds/voice.js. */
const HEARD_MS = 45, FORCE = 2300;
const MOST_RINGS = 14, DROPS = 26;

/** @type {WeakMap<HTMLElement, (props: any) => void>} */
const grids = new WeakMap();

/** @param {HTMLElement} el @param {any} props */
export default function grid(el, props) {
  if (!grids.has(el)) grids.set(el, made(el, props));
  grids.get(el)?.(props);
}

/** A place that is always the same for a message, and looks like any. @param {number} n @param {number} of */
const spot = (n, of) => (Math.abs(Math.sin(n * 12.9898) * 43758.5453) % 1) * of;
/** @param {number} is @param {number} to @param {number} by */
const toward = (is, to, by) => (Math.abs(to - is) < 0.004 ? to : is + (to - is) * by);

/** @param {HTMLElement} el @param {any} first */
function made(el, first) {
  const canvas = document.createElement("canvas"), page = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
  el.append(canvas);
  let props = first, f = field(0, ROWS), shown = new Float32Array(0), codes = new Int16Array(0);
  let pitch = 0, look = "", pen = document.createElement("canvas"), rows = 0, open = -1, came = -Infinity, strength = 0, since = 0;
  /** @type {{ x: number, y: number, at: number }[]} */
  let rings = [];
  /** @type {{ x: number, y: number, fast: number }[]} */
  let drops = [];
  /** @type {number[]} */
  let heard = [], bars = [], used = [];
  const styles = getComputedStyle(el);
  offer(el, "lamps", { at: (x) => [x, 0], ends: () => [0, 4], touch: (_, force) => { strength += Math.abs(force); } });
  new ResizeObserver(wake).observe(/** @type {Element} */ (el.parentElement?.parentElement));
  // A theme is there a little later than its fact, and nothing else says so.
  document.addEventListener("load", wake, true);

  /** The size of the lamps, and one of each colour and brightness to copy from. */
  function measure() {
    // All that the component may take, without the frame. The display itself is as wide as its lamps.
    const screen = el.parentElement, room = screen?.parentElement ? screen.parentElement.clientWidth - (screen.offsetWidth - screen.clientWidth) : 0, ratio = devicePixelRatio || 1;
    const size = Math.max(2, Math.round(Math.min(parseFloat(styles.fontSize) * APART, room / FEWEST) * ratio));
    const cols = Math.floor((room * ratio) / size), colours = TONES.map((tone) => styles.getPropertyValue(`--${tone}`).trim());
    const next = [size, cols, ...colours].join();
    if (next === look || cols < 1) return;
    look = next;
    pitch = size / ratio;
    if (cols !== f.cols) [f, shown] = [field(cols, ROWS), new Float32Array(cols * ROWS)];
    codes = new Int16Array(cols * ROWS).fill(-1);
    Object.assign(canvas, { width: cols * size, height: ROWS * size });
    Object.assign(canvas.style, { width: `${cols * pitch}px`, height: `${ROWS * pitch}px` });
    Object.assign(pen, { width: size * LEVELS, height: size * TONES.length });
    const ink = /** @type {CanvasRenderingContext2D} */ (pen.getContext("2d"));
    const disc = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ r) => { ink.beginPath(); ink.arc(x, y, r, 0, 7); ink.fill(); };
    colours.forEach((colour, tone) => {
      for (let level = 0; level < LEVELS; level++) {
        const part = level / (LEVELS - 1), x = (level + 0.5) * size, y = (tone + 0.5) * size;
        // One that is off has no colour of its own.
        [ink.fillStyle, ink.globalAlpha] = [level ? colour : colours[5], level ? 0.2 + 0.8 * part : 0.13];
        disc(x, y, size * (0.33 + 0.1 * part));
        [ink.fillStyle, ink.globalAlpha] = [colours[5], 0.45 * part ** 3];
        disc(x, y, size * 0.2);
      }
    });
  }

  animate(el, (dt, now) => {
    measure();
    if (!f.cols) return false;
    const wind = air("wind"), wet = air("wet"), by = 1 - Math.exp(-13 * dt);
    let busy = wind > 0 || wet > 0 || props.work;
    // It opens by whole lamps.
    const high = rowsFor(props), wide = props.wide || high > BAND ? 1 : 0;
    if (open < 0) [rows, open] = [high, wide];
    rows += Math.sign(high - rows) * Math.min(Math.abs(high - rows), 60 * dt);
    open += Math.sign(wide - open) * Math.min(Math.abs(wide - open), 3.5 * dt);
    busy ||= rows !== high || open !== wide;
    const hidden = Math.round((f.cols * (1 - NARROW) * (1 - open)) / 2), from = hidden, to = f.cols - hidden;
    Object.assign(el.style, { width: `${(to - from) * pitch}px`, height: `${Math.round(rows) * pitch}px` });
    canvas.style.left = `${-from * pitch}px`;

    since += dt * 1000;
    const loud = dt ? Math.min(1, (1.4 * strength) / (FORCE * dt)) ** 1.5 : 0;
    if (dt) strength = 0;
    if (loud > 0.03 || heard.some((one) => one > 0.03)) {
      for (since = Math.min(since, 4 * HEARD_MS); since > HEARD_MS; since -= HEARD_MS) heard = [loud, ...heard.slice(0, f.cols)];
      busy = true;
    } else {
      heard = [];
    }
    rings = rings.filter(({ at }) => now - at < RING_MS);
    const raid = props.raid ? now - came : Infinity;
    busy ||= rings.length > 0 || raid < RAID_MS;
    const most = Math.max(5, ...(props.vote?.answers ?? []).map((/** @type {any} */ one) => one.count));
    const step = (/** @type {number[]} */ is, /** @type {number[]} */ goal) => goal.map((one, i) => {
      const next = toward(is[i] ?? 0, one, by / 2);
      busy ||= next !== one;
      return next;
    });
    bars = step(bars, (props.vote?.answers ?? []).map((/** @type {any} */ one) => one.count / most));
    used = step(used, props.jobs.map((/** @type {any} */ job) => (job.state === "done" ? 1 : (job.used ?? 0))));
    paint(f, props, { now, from, to, raid, heard, bars, used, rings: rings.map(({ x, y, at }) => ({ x: from + x * (to - from), y, age: now - at })) });

    if (wet && Math.random() < wet * DROPS * dt) drops.push({ x: Math.floor(from + Math.random() * (to - from)), y: 0, fast: 14 + 16 * Math.random() });
    drops = drops.filter((drop) => (drop.y += drop.fast * dt) < rows);
    for (const { x, y } of drops) {
      const i = Math.floor(y) * f.cols + x;
      if (f.light[i] < 0.6) [f.light[i], f.tone[i]] = [0.6, 0];
    }

    const size = canvas.width / f.cols, gust = wind * (2 + 1.2 * Math.sin(now / 700));
    for (let i = 0; i < shown.length; i++) {
      // The wind comes from the right and leans on what is high up.
      const row = Math.floor(i / f.cols), col = i % f.cols, lean = gust ? Math.round(gust * (1 - row / rows)) : 0;
      const at = col + lean < f.cols ? i + lean : -1, goal = at < 0 ? 0 : f.light[at];
      shown[i] = toward(shown[i], goal, goal > shown[i] ? Math.min(1, 2 * by) : by);
      busy ||= shown[i] !== goal;
      const level = Math.round(shown[i] * (LEVELS - 1)), tone = goal > 0 ? f.tone[at] : Math.max(0, codes[i] >> 4), code = (tone << 4) | level;
      if (code === codes[i]) continue;
      codes[i] = code;
      page.clearRect(col * size, row * size, size, size);
      page.drawImage(pen, level * size, tone * size, size, size, col * size, row * size, size, size);
    }
    return busy;
  }, () => document.removeEventListener("load", wake, true));

  return (/** @type {any} */ next) => {
    const now = performance.now();
    if (next.messages > props.messages) {
      rings = [...rings, { x: spot(next.messages, 1), y: Math.floor(spot(next.messages + 0.5, BAND)), at: now }].slice(-MOST_RINGS);
    }
    if (next.raid?.live && next.raid.id !== (props === next ? undefined : props.raid?.id)) came = now;
    if (!next.raid) came = -Infinity;
    // An answer or a job that is somebody else's begins at nothing.
    if (next.vote?.answers.length !== props.vote?.answers.length) bars = [];
    used = next.jobs.map((/** @type {any} */ { id }) => used[props.jobs.findIndex((/** @type {any} */ job) => job.id === id)] ?? 0);
    props = next;
    wake();
  };
}
