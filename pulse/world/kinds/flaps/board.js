// @ts-check
// The cells. One that gets another letter flips a few times until it is there, and the ones to the right follow. Only what moves is
// touched in a frame.
import { air, animate, offer, wake } from "../../kit.js";
import { cells, COLS, FULL } from "./text.js";

/** At most, without the one at the foot. */
export const ROWS = 8;
/** How long one flip takes, and how much later the next column and the next row begin. */
const FLIP_MS = 80, COLUMN_MS = 11, ROW_MS = 35;
/** What a cell shows on its way, and what it shows for a message. */
const ON_THE_WAY = "AEIOUNRSTLCDMPBG0123456789", MARK = "•";
/** As long as it takes to fade. */
export const LEAVE_MS = 300;
/** A few messages at once are seen one by one, and more would say nothing more. */
const FLICKS = 5, FLICK_MS = 70;
/** How many cells the rain hits in a second. */
const DROPS = 12;
/** How fast a voice goes from the middle to both ends, and the force that shuts a flap. */
const VOICE_MS = 16, FORCE = 38;

/** `letter` is where it is going, `way` what it shows until it is there, and `done` how much of that it has shown.
 * @typedef {{ el: HTMLElement, col: number, row: number, letter: string, loud: boolean, start: number, way: string[], done: number }} Cell */
/** @type {WeakMap<HTMLElement, (props: any) => void>} */
const boards = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {any} props */
export default function board(el, props) {
  if (!boards.has(el)) boards.set(el, make(el, props));
  boards.get(el)?.(props);
}

/** @param {Cell} cell @param {string} letter */
function write({ el, loud }, letter) {
  const full = letter === FULL;
  el.textContent = full ? "" : letter;
  el.toggleAttribute("data-full", full);
  el.toggleAttribute("data-mark", letter === MARK);
  el.toggleAttribute("data-loud", loud && !full);
  // A sign of two widths, such as an emoji.
  el.toggleAttribute("data-wide", /[\u1100-\u11ff\u2e80-\ud7ff\uf900-\ufaff\uff00-\uff60]|\p{Extended_Pictographic}/u.test(letter));
}

/** `high` is how many rows it has at most. @param {HTMLElement} el @param {{ name: string, high: number, foot?: unknown }} how */
function make(el, { name, high, foot }) {
  el.style.setProperty("--rows", String(high + (foot ? 1 : 0)));
  const rows = Array.from({ length: high + (foot ? 1 : 0) }, () => document.createElement("div"));
  /** @type {Cell[][]} */
  const grid = rows.map((line, row) => Array.from({ length: COLS }, (_, col) => {
    const one = document.createElement("i");
    line.append(one);
    return { el: one, col, row, letter: "", loud: false, start: 0, way: [], done: 0 };
  }));
  el.append(...rows);
  // A voice and the wind move the foot, or without one all of it.
  const last = foot ? grid[high] : grid.flat();
  /** @type {Set<Cell>} */
  const moving = new Set();
  /** How loud the voice was, the newest first. The cells further from the middle show what is older. */
  const heard = new Float64Array(COLS / 2 + 1);
  let push = 0, late = 0, fluttered = false, open = 0, messages = NaN, first = true;

  /** @param {Cell} cell @param {number} start @param {string[]} way */
  const flip = (cell, start, way) => { moving.add(Object.assign(cell, { start, way, done: 0 })); };
  /** One that rests, on a row that is open. @param {boolean} blank */
  const any = (blank) => {
    const free = [...grid.slice(0, open), ...(foot ? [grid[high]] : [])].flat().filter((cell) => !moving.has(cell) && (!blank || !cell.letter));
    return free[Math.floor(Math.random() * free.length)];
  };

  offer(el, name, {
    at: (x) => [x, 0],
    // A voice comes a little before the end, which is the middle here.
    ends: () => [0, COLS / 2 + 4],
    touch: (_, force) => { push = Math.min(1, Math.max(push, Math.abs(force) / FORCE)); },
  });

  animate(el, (dt, now) => {
    const wind = air("wind"), wet = air("wet");
    if (Math.random() < wet * DROPS * dt) {
      const cell = any(false);
      if (cell) flip(cell, now, [cell.letter]);
    }
    for (late += 1000 * dt; late >= VOICE_MS; late -= VOICE_MS) {
      heard.copyWithin(1, 0);
      heard[0] = push;
      push = push < 0.02 ? 0 : push * 0.6;
    }
    const talks = push > 0 || heard.some((loud) => loud > 0.02);
    const flutters = talks || wind > 0;
    for (const cell of moving) {
      const past = (now - cell.start) / FLIP_MS;
      // The letter changes while the flap is shut.
      while (cell.done < cell.way.length && past >= cell.done + 0.5) write(cell, cell.way[cell.done++]);
      const over = past >= cell.way.length;
      if (over) moving.delete(cell);
      cell.el.style.scale = over || past < 0 ? "" : `1 ${Math.abs(Math.cos(Math.PI * past)).toFixed(2)}`;
    }
    if (flutters || fluttered) {
      for (const cell of last) {
        if (moving.has(cell)) continue;
        const shut = 0.7 * heard[Math.floor(Math.abs(cell.col - COLS / 2 + 0.5))] + wind * 0.3 * (1 + Math.sin(cell.col / 3 + now / 260)) / 2;
        cell.el.style.scale = flutters && shut > 0.01 ? `1 ${(1 - Math.min(0.8, shut)).toFixed(2)}` : "";
      }
      fluttered = flutters;
    }
    return moving.size > 0 || flutters || wet > 0;
  });

  return (/** @type {{ rows: import("./text.js").Row[], foot?: import("./text.js").Row, messages: number }} */ props) => {
    const now = performance.now();
    open = Math.min(high, props.rows.length);
    grid.forEach((line, row) => {
      const told = row === high ? props.foot : props.rows[row], box = rows[row];
      if (row < high) box.toggleAttribute("data-shut", row >= open);
      // One that shuts keeps its colour until its letters are gone.
      if (told?.tone) box.dataset.tone = told.tone;
      box.style.setProperty("--part", String(told?.part ?? 0));
      cells(told).forEach(({ letter, loud }, col) => {
        const cell = line[col];
        if (cell.letter === letter && cell.loud === loud) return;
        const same = cell.letter === letter;
        Object.assign(cell, { letter, loud });
        if (first || same) return moving.has(cell) || write(cell, letter);
        const way = Array.from({ length: letter && letter !== FULL ? 1 + ((col + row) % 2) : 0 }, () => ON_THE_WAY[Math.floor(Math.random() * ON_THE_WAY.length)]);
        flip(cell, now + COLUMN_MS * col + (row === high ? 0 : ROW_MS * row), [...way, letter]);
      });
    });
    const more = Math.min(FLICKS, props.messages - messages);
    for (let i = 0; i < more; i++) {
      const cell = any(true);
      if (cell) flip(cell, now + FLICK_MS * i, [MARK, MARK, MARK, ""]);
    }
    if (!Number.isNaN(props.messages)) messages = props.messages;
    first = false;
    wake();
  };
}
