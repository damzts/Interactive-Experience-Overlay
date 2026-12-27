import assert from "node:assert/strict";
import { test } from "node:test";
import { flaps, newest, pages } from "./kinds/flaps/look.js";
import board, { ROWS } from "./kinds/flaps/board.js";
import { cells, COLS, FULL, large, letters, wrap } from "./kinds/flaps/text.js";
import { place } from "./kit.js";

const fact = (id, kind, props, live = true) => ({ id, kind, props, live });
const vote = (state, extra = {}) => fact("vote", "vote", { state, question: "Weather?", text: "Rain wins", note: "9 s left",
  answers: [{ call: "!1", text: "rain", count: 4, won: state === "done" }, { call: "!2", text: "wind", count: 1, won: false }], ...extra });
const job = (id, state, extra = {}) => fact(id, "job", { who: "coder", what: "fix it", note: "", state, ...extra });
const line = (row) => cells(row).map(({ letter }) => letter || " ").join("").trimEnd();
const shown = ({ drawn }) => drawn[0].props.rows.map(line);
const ROLES = { notice: "hint" };
const told = (...facts) => { const one = flaps(ROLES[facts[0].kind] ?? facts[0].kind)()(facts, 0); return one.drawn.length ? shown(one) : []; };

test("text is divided between words, keeps its accents, and loses nothing", () => {
  assert.deepEqual(wrap("el botón de la mañana", 9), ["EL BOTÓN", "DE LA", "MAÑANA"]);
  assert.deepEqual(wrap("abcdefgh ij", 3), ["ABC", "DEF", "GH", "IJ"]);
  assert.deepEqual(wrap(null, 9), []);
  assert.equal(letters("n\u0303👩‍🚀").length, 2);
});

test("a vote, a job, a question and a hint each have their rows", () => {
  const open = told(vote("open"));
  assert.match(open[0], /^WEATHER\? +9 S LEFT$/);
  assert.match(open[1], /^!1 RAIN +4$/);
  assert.equal(open.length, 3);
  assert.deepEqual(told(vote("done")).map((one) => one.replace(/ +/g, " ")), ["WEATHER? ✓", "!1 RAIN 4", "RAIN WINS"]);
  assert.equal(told(vote("failed", { text: "too few" }))[1], "TOO FEW");
  assert.match(told(job("a", "working", { used: 0.42 }))[0], /^CODER {7}FIX IT +42%$/);
  assert.match(told(job("a", "failed"))[0], /^CODER +✕$/);
  assert.match(told(fact("q", "question", { title: "Owl", text: "¿qué?" })).join("|"), /^OWL +\?\|¿QUÉ\?$/);
  assert.equal(told(fact("n", "notice", { title: "You can", text: "call Ene" }))[1], "CALL ENE");
});

test("beside chat there is one row, with Claude and what it used", () => {
  const { drawn } = flaps("crowd")()([fact("w", "work", { text: "A bridge" }), fact("u", "usage", { cost: "$1" })], 0);
  assert.match(line(drawn[0].props.foot), /^● A BRIDGE +\$1$/);
  assert.deepEqual(drawn[0].props.rows, []);
});

test("a raid has the whole board, once, and then a row", () => {
  const look = flaps("raid")(), raid = fact("r", "raid", { viewers: 42 });
  const first = look([raid], 0);
  assert.ok(shown(first).some((row) => row.includes(FULL)));
  assert.deepEqual(shown(look([raid], first.until)), ["» +42"]);
  assert.equal(look([raid], first.until + 1).until, Infinity);
  assert.deepEqual(shown(flaps("raid")()([{ ...raid, live: undefined }], 0)), ["» +42"], "an old one is no news");
  for (const number of ["+1", "+42", "+1234", "+99999999"]) for (const row of large(number)) assert.ok(letters(row.words[0]?.text ?? "").length <= COLS);
});

test("all of a long report is seen, one page after the other", () => {
  const words = Array.from({ length: 60 }, (_, i) => `word${i}`), look = flaps("job")(), facts = [job("a", "done", { what: words.join(" "), read_seconds: 12 })];
  let seen = "", now = 0;
  for (let i = 0; i < 9; i++) { const one = look(facts, now); assert.ok(one.until > now); seen += ` ${shown(one).join(" ")} `; now = one.until; }
  for (const word of words) assert.ok(seen.includes(` ${word.toUpperCase()} `), word);
});

test("more jobs than fit take turns, the first stays, and all is seen", () => {
  const facts = [job("a", "done", { who: "first" }), job("b", "failed", { who: "second", what: "word ".repeat(40) }), job("c", "done", { who: "third", what: "word ".repeat(40) })];
  const look = flaps("job")(), seen = new Set();
  let now = 0;
  for (let i = 0; i < 20; i++) {
    const one = look(facts, now), rows = shown(one);
    assert.ok(rows.length <= ROWS && one.until > now);
    rows.forEach((row) => seen.add(row.split(" ")[0]));
    now = one.until;
  }
  for (const word of ["FIRST", "SECOND", "THIRD"]) assert.ok(seen.has(word), word);
  const sizes = (...all) => pages(all.map((size) => ({ props: { size } }))).map((page) => page.map(({ props }) => props.size));
  assert.deepEqual([sizes(), sizes(3), sizes(4, 4, 2), sizes(4, 5)], [[], [[3]], [[4, 4], [4, 2]], [[4], [5]]]);
  const last = (high, ...all) => newest(all.map((size) => ({ props: { size } })), high).map((page) => page.length);
  assert.deepEqual([last(8), last(8, 1, 2), last(3, 2, 2, 1)], [[], [2], [2]], "of chat the last lines stay");
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.deepEqual([told(fact("v", "vote", {})), told(fact("r", "raid", {}))], [[], []]);
  assert.equal(told(job("a", "working", { who: null, what: undefined, used: "x" })).length, 1);
});

test("cells flip to their letter and then rest, and a voice and a message move them", (t) => {
  const frames = [], clock = { ms: performance.now() };
  const el = () => ({ dataset: {}, children: [], textContent: "", isConnected: true, style: { setProperty() {} }, toggleAttribute() {}, append(...more) { this.children.push(...more); } });
  Object.assign(globalThis, { document: { createElement: el, documentElement: el() }, requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => { delete globalThis.document; delete globalThis.requestAnimationFrame; });
  t.mock.method(performance, "now", () => clock.ms);
  const run = () => { for (let i = 0; i < 2000; i++) { const f = frames.shift(); if (!f) return i; f((clock.ms += 16)); } return Infinity; };
  const box = el(), props = { name: "flaps", high: 3, rows: [], foot: { words: [] } };
  const draw = (messages, ...rows) => board(box, { ...props, rows, messages });
  const row = (i) => box.children[i].children.map((one) => one.textContent || " ").join("").trimEnd();
  const rests = () => box.children.every((one) => one.children.every(({ style }) => !style.scale));
  draw(1);
  assert.ok(run() <= 2);
  draw(1, { words: [{ at: 0, text: "HOLA" }, { at: COLS - 1, text: "!" }] }, { words: [{ at: 0, text: "MAÑANA" }] });
  assert.ok(run() > 5);
  assert.match(row(0), /^HOLA +!$/);
  assert.equal(row(1), "MAÑANA");
  assert.ok(rests());
  draw(3);
  assert.ok(run() < 200);
  assert.ok(box.children.every((_, i) => row(i) === "") && rests());
  place("flaps").touch(20, 30);
  draw(3);
  const swings = run();
  assert.ok(swings > 5 && swings < 200 && rests());
});
