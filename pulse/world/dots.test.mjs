import assert from "node:assert/strict";
import { test } from "node:test";
import { dots, kinds, parts } from "./kinds/dots/look.js";
import { columns, HIGH } from "./kinds/dots/letters.js";
import { BAND, field, MAIN, paint, NAME, rowsFor, TONES } from "./kinds/dots/paint.js";

const put = (id, kind, props, live = true) => ({ id, kind, props, live });
const answers = [{ call: "!1", text: "rain", count: 4, won: true }, { call: "!2", text: "wind", count: 1, won: false }];
const vote = (state = "open") => put("v", "vote", { question: "Weather?", text: "Type !1", note: "9 s left", state, answers });
const job = (id, state, more) => put(id, "job", { who: id, what: "Fix it.", note: "", state, used: 0.5, ...more });
const ROLES = { crowd: "crowd", usage: "cost", raid: "raid", vote: "vote", job: "job", work: "work", question: "question", notice: "hint", caption: "says" };
const crowd = [put("c", "crowd", { messages: 7 }), put("w", "work", { work: "reply", title: "Thinking", text: "A bridge" })];
const raid = put("r", "raid", { viewers: 42 });
/** What a component for the first of these facts draws. */
const seen = (facts) => {
  const { drawn, until } = dots(ROLES[facts[0].kind])()(facts, 0);
  assert.equal(until, Infinity);
  assert.equal(new Set(drawn.map(({ id }) => id)).size, drawn.length, "every id once");
  assert.ok(drawn.every(({ kind, part }) => kinds[kind] && parts.includes(part)));
  return { lamps: drawn.find(({ kind }) => kind === "grid")?.props, items: drawn.filter(({ kind }) => kind === "item"), voice: drawn.filter(({ kind }) => kind === "voice") };
};
const still = { now: 0, from: 0, to: 150, raid: Infinity, rings: [], heard: [], bars: [], used: [] };
/** The picture of these facts, a line for each row. */
const picture = (facts, moving = {}) => {
  const f = field(150, BAND + MAIN);
  paint(f, seen(facts).lamps, { ...still, ...moving });
  return { f, lit: (from = 0, to = f.rows) => f.light.slice(from * f.cols, to * f.cols).filter((one) => one > 0.4).length };
};

test("what is short is on the lamps, and what has to be read is below them", () => {
  const { lamps, items } = seen(crowd);
  assert.deepEqual([lamps.messages, lamps.work, items], [7, true, []]);
  const cost = seen([put("u", "usage", { cost: "~$0.42", tokens: "31k tokens", calls: "3 calls" })]);
  assert.deepEqual([cost.lamps.title, cost.items[0].props.text], ["~$0.42", "3 calls"]);
  assert.deepEqual(seen([raid]).lamps.raid, { id: "r", viewers: 42, live: true });
  assert.deepEqual(seen([vote()]).lamps.vote.answers, [{ call: "!1", count: 4 }, { call: "!2", count: 1 }]);
  const jobs = seen([job("a", "working"), job("b", "done")]);
  assert.deepEqual(jobs.lamps.jobs.map(({ who, state, used }) => [who, state, used]), [["a", "working", 0.5], ["b", "done", 0.5]]);
  assert.deepEqual(jobs.items.map(({ props }) => [props.of, props.small]), [["ended", false], ["job", true]]);
  const asked = seen([put("q", "question", { title: "Cloud", text: "What first?" })]);
  assert.deepEqual([asked.lamps.title, asked.items[0].props.text], ["Cloud", "What first?"]);
  assert.deepEqual(seen([put("p", "caption", { by: "persona", text: "Hello" }), put("h", "caption", { by: "host", text: "Hi" })]).voice.map(({ props }) => props.text), ["Hello"], "only a persona is heard");
});

test("a persona has its name in lamps, which are bright when it is called", () => {
  const who = (id) => ({ id, name: id }), cast = put("cast", "cast", { personas: ["ene", "kaz", "ana"].map(who) });
  const speaker = (id, talking) => put(`s-${id}`, "speaker", { talking, who: who(id) });
  const lamps = (...facts) => dots("cast")()([cast, ...facts], 0).drawn.find(({ kind }) => kind === "grid").props;
  const lit = (props) => { const f = field(100, 3 * NAME + 2); paint(f, props, { ...still, to: 100 }); return Array.from({ length: 3 }, (_, i) => f.light.slice(i * NAME * 100, (i + 1) * NAME * 100).reduce((a, b) => Math.max(a, b))); };
  assert.equal(rowsFor(lamps()), 3 * NAME + 2);
  const [talks, thinks, waits] = lit(lamps(speaker("ene", true), speaker("kaz", false)));
  assert.ok(talks > thinks && thinks > waits && waits > 0.3, `${talks} ${thinks} ${waits}`);
});

test("a vote that is over keeps the winner, and says what came out", () => {
  const { lamps, items } = seen([vote("done")]);
  assert.deepEqual(lamps.vote.answers, [{ call: "!1", count: 4 }]);
  assert.equal(items[0].props.text, "Type !1");
  assert.equal(items[0].props.rows, undefined);
});

test("more jobs than there are rows are a number, without words", () => {
  const { lamps, items } = seen(["a", "b", "c", "d"].map((id) => job(id, "working")));
  assert.deepEqual(lamps.jobs.map(({ who }) => who), ["d", "+3"]);
  assert.equal(items.length, 1);
});

const QUIET = [crowd[0]];

test("without a fact there is nothing, and in a silence only a dark band", () => {
  assert.deepEqual(dots("crowd")()([], 0).drawn, []);
  assert.equal(rowsFor(seen(QUIET).lamps), BAND);
  assert.equal(picture(QUIET).lit(), 0);
  assert.equal(rowsFor(seen([job("a", "working")]).lamps), HIGH + 1);
  assert.equal(rowsFor(seen([vote()]).lamps), MAIN);
});

test("a raid is a wave, and then how many came", () => {
  assert.ok(picture([raid], { raid: 3000 }).lit() > 50);
  assert.ok(picture([raid], { raid: Infinity }).lit() > 50, "it stays");
});

test("a column and a row of lamps grow with their number, a ring and a voice are seen", () => {
  assert.ok(picture([vote()], { bars: [0.8, 0.2] }).lit() > picture([vote()], { bars: [0.2, 0.2] }).lit());
  assert.ok(picture([job("a", "working")], { used: [0.9] }).lit() > picture([job("a", "working")], { used: [0.1] }).lit());
  assert.ok(picture(QUIET, { rings: [{ x: 70, y: 4, age: 300 }] }).lit() > 0);
  assert.ok(picture(QUIET, { heard: Array(40).fill(0.8) }).lit() > 100);
});

test("nothing is lit outside, however narrow it is", () => {
  const many = put("v", "vote", { question: "", text: "", note: "", state: "open", answers: Array.from({ length: 9 }, (_, i) => ({ call: `!${i}`, text: "", count: 12345, won: false })) });
  for (const cols of [1, 12, 60, 104]) for (const facts of [[many], crowd, [raid], [job("a", "working"), job("b", "done")]]) {
    const f = field(cols, BAND + MAIN);
    paint(f, seen(facts).lamps, { ...still, to: cols, bars: Array(9).fill(1), used: [1, 1] });
    assert.ok(f.light.every((one) => one >= 0 && one <= 1));
  }
});

test("letters: accents are left out, only whole ones are cut, and any other has a shape", () => {
  assert.deepEqual(columns("ñá"), columns("NA"));
  assert.equal(columns("AAA", 11).length, 11);
  assert.equal(columns("AAA", 10).length, 5);
  assert.ok(columns("字").length > 0);
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.equal(seen([put("v", "vote", { state: "open" })]).lamps, undefined);
  assert.equal(seen([put("r", "raid", {})]).lamps, undefined);
  assert.equal(seen([job("j", "working", { used: "much" })]).lamps.jobs[0].used, null);
  const { lamps } = seen([put("c", "crowd", {})]);
  assert.equal(lamps.messages, 0);
  assert.equal(seen([put("u", "usage", {})]).lamps, undefined);
});

test("the lamps move after a message, a raid and a voice, come to rest, and then draw no frame", async (t) => {
  const { place, wake } = await import("./kit.js");
  const frames = [], clock = { ms: performance.now() };
  let painted = 0;
  const pen = { beginPath() {}, arc() {}, fill() {}, clearRect() {}, drawImage() { painted++; } };
  const el = () => ({ dataset: {}, style: {}, isConnected: true, clientWidth: 1200, offsetWidth: 1200, append() {}, getContext: () => pen });
  const before = { ...globalThis };
  Object.assign(globalThis, {
    document: { createElement: el, addEventListener() {}, removeEventListener() {} }, devicePixelRatio: 1,
    getComputedStyle: () => ({ fontSize: "28px", getPropertyValue: () => "#fff" }), ResizeObserver: class { observe() {} },
    requestAnimationFrame: (f) => frames.push(f),
  });
  t.mock.method(performance, "now", () => clock.ms);
  t.after(() => { for (const name of ["document", "devicePixelRatio", "getComputedStyle", "ResizeObserver", "requestAnimationFrame"]) globalThis[name] = before[name]; });
  const run = () => { for (let i = 0; i < 3000; i++) { const f = frames.shift(); if (!f) return i; f((clock.ms += 16)); } return Infinity; };
  const box = Object.assign(el(), { parentElement: Object.assign(el(), { parentElement: el() }) });
  const draw = (facts) => kinds.grid.default(box, seen(facts).lamps);
  const says = (messages) => put("c", "crowd", { messages });
  draw([says(1)]);
  assert.ok(run() <= 3, "nothing happened yet");
  for (const facts of [[says(2)], [put("r", "raid", { viewers: 9 })], [vote()], [job("a", "working")], [says(3)]]) {
    painted = 0;
    draw(facts);
    const drew = run();
    assert.ok(drew > 5 && drew < 600, `${drew} frames`);
    assert.ok(painted > 0);
    wake();
    assert.ok(run() <= 1, "at rest");
  }
  const lamps = place("dots-crowd");
  lamps.touch(lamps.ends()[1], 40);
  wake();
  assert.ok(run() < 600);
});
