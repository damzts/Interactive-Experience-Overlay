// @ts-check
// Each thing that is told as rows of the board. What is longer than its room is told in turns.
import { news, standing } from "../../facts.js";
import { chunks, COLS, letters, right, wrap } from "./text.js";

/** `size` is how many rows it takes, and `need` how long it takes to read all of it, in milliseconds. `turn` says which of several
 * texts is up now.
 * @typedef {(name: string, of: number, ms: number) => number} Turn
 * @typedef {{ size: number, need: number, rows: (turn: Turn) => import("./text.js").Row[] }} Block */

const WHO = 10, NAME = 13, WHAT = 22, TEXT_ROWS = 3, ANSWERS = 7;
/** How long rows of text stay. */
const reads = (/** @type {number} */ rows) => 1500 + 1500 * rows;
/** @type {Record<string, string>} */
const MARKS = { working: "▸", done: "✓", failed: "✕" };

/** A title, and below it a text over the whole width. @param {any} said @param {string} [mark] @param {number} [ms] For all of it. @returns {Block} */
function told({ title, text, tone }, mark = "", ms = 0) {
  const pages = chunks(wrap(text, COLS), TEXT_ROWS), size = pages[0].length;
  const each = Math.max(reads(size), ms / pages.length);
  // Beside the title is room for the mark and for which page it is.
  const heads = wrap(title, COLS - 8);
  return {
    size: 1 + size,
    need: Math.max(each * pages.length, heads.length * reads(1)),
    rows(turn) {
      const page = turn("text", pages.length, each);
      const end = [pages.length > 1 && `${page + 1}/${pages.length}`, mark].filter(Boolean).join(" ");
      const head = { tone, words: [{ at: 0, text: heads[turn("title", heads.length, reads(1))] ?? "", loud: true }, right(end, true)] };
      return [head, ...Array.from({ length: size }, (_, i) => ({ tone, words: [{ at: 0, text: pages[page][i] ?? "" }] }))];
    },
  };
}

/** @param {any} job @returns {Block} */
export function job(job) {
  const said = news.job(job);
  if (said.tone !== "working") return told(said, MARKS[said.tone], 1000 * (job.read_seconds ?? 0));
  const names = wrap(said.title, WHO), known = typeof said.used === "number", part = known ? Math.min(1, Math.max(0, said.used)) : 0;
  // What was asked, and then the step it is on.
  const texts = [...wrap(said.text, WHAT).map((text) => ({ text })), ...wrap(said.note, WHAT).map((text) => ({ text, loud: true }))];
  const state = job.state === "starting" ? "…" : known ? `${Math.round(100 * part)}%` : MARKS.working;
  return {
    size: 1,
    need: reads(1) * Math.max(names.length, texts.length),
    rows: (turn) => [{
      tone: "working",
      part,
      words: [{ at: 0, text: names[turn("who", names.length, reads(1))] ?? "", loud: true },
        { at: WHO + 2, text: "", ...texts[turn("what", texts.length, reads(1))] }, right(state, true)],
    }],
  };
}

/** @param {any} vote @returns {Block} */
export function vote(vote) {
  if (vote.state === "failed") return told(news.vote(vote));
  const open = vote.state === "open", tone = open ? "asks" : "done";
  const answers = chunks(standing(vote), ANSWERS), most = Math.max(1, ...answers.flat().map(({ count }) => count));
  const note = open ? wrap(vote.note, 14)[0] ?? "" : MARKS.done, heads = wrap(vote.question, COLS - 2 - letters(note).length);
  const calls = Math.max(0, ...answers.flat().map(({ call }) => letters(call).length)) + 1;
  // How it ended. While it is open, each answer says what to type.
  const ends = open ? [] : wrap(vote.text, COLS);
  const size = 1 + answers[0].length + (ends.length && 1);
  const texts = answers.flat().map(({ text }) => wrap(text, COLS - calls - 6));
  return {
    size,
    need: reads(1) * Math.max(heads.length, ends.length, ...texts.map((one) => one.length)) + reads(ANSWERS) * (answers.length - 1),
    rows(turn) {
      const page = turn("answers", answers.length, reads(ANSWERS));
      const rows = Array.from({ length: answers[0].length }, (_, i) => {
        const one = answers[page][i];
        if (!one) return { words: [] };
        const text = texts[page * ANSWERS + i];
        return { tone, part: one.count / most, words: [{ at: 0, text: one.call, loud: true },
          { at: calls, text: text[turn(`answer-${one.at}`, text.length, reads(1))] ?? "" }, right(String(one.count), true)] };
      });
      const head = { tone, words: [{ at: 0, text: heads[turn("title", heads.length, reads(1))] ?? "", loud: true }, right(note)] };
      const end = ends.length ? [{ tone, words: [{ at: 0, text: ends[turn("ends", ends.length, reads(1))] }] }] : [];
      return [head, ...rows, ...end];
    },
  };
}

/** @param {any} question @returns {Block} */
export const question = ({ title, text }) => told({ title, text, tone: "asks" }, "?");
/** @param {any} notice @returns {Block} */
export const notice = (notice) => told(news.notice(notice), "!");
/** @param {any} raid @returns {Block} */
export const raid = ({ viewers }) => told({ title: `» +${viewers}`, text: "", tone: "done" });

/** @param {any} work @returns {Block} */
export const work = (work) => told(news.work(work), "●");
/** What a persona says, or what is on. @param {any} card @returns {Block} */
export const card = ({ title, text, of }) => told({ title, text, tone: of === "now" ? "done" : "" }, of === "now" ? "" : "“");

/** @type {Record<string, { mark: string, tone: string }>} */
const DOES = { waits: { mark: "", tone: "" }, thinks: { mark: "…", tone: "work" }, talks: { mark: "◂", tone: "done" } };
/** A persona has a row, and its name is lit when it was called. @param {any} card @returns {Block} */
export const person = ({ name, does }) => {
  const names = wrap(name, COLS - 3), { mark, tone } = DOES[does];
  return { size: 1, need: reads(1), rows: (turn) => [{ tone, part: does === "waits" ? 0 : 1, words: [{ at: 0, text: names[turn("name", names.length, reads(1))] ?? "", loud: does !== "waits" }, right(mark, true)] }] };
};

/** A line of chat: who, and beside it what. @param {any} card @returns {Block} */
export const line = ({ title, text }) => {
  const names = wrap(title, NAME), texts = chunks(wrap(text, COLS - NAME - 1), 2), size = Math.max(1, texts[0].length);
  return { size, need: reads(size), rows: (turn) => {
    const now = texts[turn("text", texts.length, reads(size))];
    return Array.from({ length: size }, (_, i) => ({ words: [{ at: 0, text: i ? "" : names[0] ?? "", loud: true }, { at: NAME + 1, text: now[i] ?? "" }] }));
  } };
};

/** The row of what is always there. `work` is what Claude thinks about, or nothing while it rests. @param {{ text?: unknown } | undefined} work
 * @param {string} spent @param {Turn} turn @returns {import("./text.js").Row} */
export function foot(work, spent, turn) {
  const texts = wrap(work?.text, COLS - 4 - letters(spent).length);
  return { tone: "work", words: [...(work ? [{ at: 0, text: "●", loud: true }, { at: 2, text: texts[turn("work", texts.length, reads(1))] ?? "" }] : []), right(spent)] };
}
