import assert from "node:assert/strict";
import { test } from "node:test";
import make, { kinds, parts } from "./components/dots/dots.js";
import { columns, HIGH } from "./components/dots/letters.js";
import { BAND, field, MAIN, paint, RAID_MS, rowsFor, TONES } from "./components/dots/paint.js";

const put = (id, kind, props, live = true) => ({ id, kind, props, live });
const answers = [{ call: "!1", text: "rain", count: 4, won: true }, { call: "!2", text: "wind", count: 1, won: false }];
const vote = (state = "open") => put("v", "vote", { question: "Weather?", text: "Type !1", note: "9 s left", state, answers });
const job = (id, state, more) => put(id, "job", { who: id, what: "Fix it.", note: "", state, used: 0.5, ...more });
const FACTS = [
  put("c", "crowd", { messages: 7 }), put("r", "raid", { viewers: 42 }), vote(), job("a", "working"), job("b", "done"),
  put("w", "work", { work: "reply", title: "Thinking", text: "A bridge" }), put("u", "usage", { cost: "$0.42", tokens: "31k" }),
  put("q", "question", { title: "Cloud", text: "What first?" }), put("n", "notice", { title: "You can", text: "call her", soon: false }),
  put("p", "caption", { by: "persona", text: "Hello" }), put("h", "caption", { by: "host", text: "Hi" }),
];
const seen = (facts) => {
  const { drawn, until } = make()(facts, 0);
  assert.equal(until, Infinity);
  assert.equal(new Set(drawn.map(({ id }) => id)).size, drawn.length, "every id once");
  assert.ok(drawn.every(({ kind, part }) => kinds[kind] && parts.includes(part)));
  return { lamps: drawn.find(({ kind }) => kind === "grid").props, items: drawn.filter(({ kind }) => kind === "item"), voice: drawn.filter(({ kind }) => kind === "voice") };
};
const still = { now: 0, from: 0, to: 150, raid: Infinity, rings: [], heard: [], bars: [], used: [] };
/** The picture of these facts, a line for each row. */
const picture = (facts, moving = {}) => {
  const f = field(150, BAND + MAIN);
  paint(f, seen(facts).lamps, { ...still, ...moving });
  return { f, lit: (from = 0, to = f.rows) => f.light.slice(from * f.cols, to * f.cols).filter((one) => one > 0.4).length };
};

test("all that the wires tell is on the lamps or in words, and what matters most is large", () => {
  const { lamps, items, voice } = seen(FACTS);
  assert.deepEqual([lamps.messages, lamps.raid, lamps.work, lamps.usage], [7, { id: "r", viewers: 42, live: true }, true, "$0.42"]);
  assert.deepEqual(lamps.vote.answers, [{ call: "!1", count: 4 }, { call: "!2", count: 1 }]);
  assert.deepEqual(lamps.jobs.map(({ who, state, used }) => [who, state, used]), [["a", "working", 0.5], ["b", "done", 0.5]]);
  assert.deepEqual(items.map(({ props }) => [props.of, props.small]), [["question", false], ["vote", true], ["ended", true], ["job", true], ["work", true], ["notice", true]]);
  assert.deepEqual(voice.map(({ props }) => props.text), ["Hello"], "only a persona is heard");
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

const QUIET = [FACTS[0]];

test("without a fact there is nothing, and in a silence only a dark band", () => {
  assert.deepEqual(make()([], 0).drawn, []);
  assert.equal(rowsFor(seen(QUIET).lamps), BAND);
  assert.equal(picture(QUIET).lit(), 0);
  assert.equal(rowsFor(seen([job("a", "working")]).lamps), BAND + HIGH + 1);
  assert.equal(rowsFor(seen([vote()]).lamps), BAND + MAIN);
});

test("a raid has the display to itself, and then makes room", () => {
  const facts = [put("r", "raid", { viewers: 42 }), vote()], asks = TONES.indexOf("asks");
  const during = picture(facts, { raid: 3000 }), after = picture(facts, { raid: RAID_MS });
  assert.ok(during.lit(BAND) > 50 && !during.f.tone.includes(asks));
  assert.ok(after.f.tone.includes(asks));
  assert.ok(picture(facts.slice(0, 1), { raid: Infinity }).lit(BAND) > 50, "alone it stays");
});

test("a column and a row of lamps grow with their number, a ring and a voice are seen", () => {
  assert.ok(picture([vote()], { bars: [0.8, 0.2] }).lit() > picture([vote()], { bars: [0.2, 0.2] }).lit());
  assert.ok(picture([job("a", "working")], { used: [0.9] }).lit() > picture([job("a", "working")], { used: [0.1] }).lit());
  assert.ok(picture(QUIET, { rings: [{ x: 70, y: 4, age: 300 }] }).lit() > 0);
  assert.ok(picture(QUIET, { heard: Array(40).fill(0.8) }).lit() > 100);
});

test("nothing is lit outside, however narrow it is", () => {
  const many = put("v", "vote", { question: "", text: "", note: "", state: "open", answers: Array.from({ length: 9 }, (_, i) => ({ call: `!${i}`, text: "", count: 12345, won: false })) });
  for (const cols of [1, 12, 60, 104]) {
    const f = field(cols, BAND + MAIN);
    paint(f, seen([...FACTS.filter(({ kind }) => kind !== "vote" && kind !== "raid"), many]).lamps, { ...still, to: cols, bars: Array(9).fill(1), used: [1, 1] });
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
  const { lamps, items } = seen([put("v", "vote", { state: "open" }), put("j", "job", { used: "much" }), put("r", "raid", {}), put("u", "usage", {}), put("c", "crowd", {}), FACTS[7]]);
  assert.deepEqual([lamps.vote, lamps.raid, lamps.usage, lamps.messages, lamps.jobs[0].used], [undefined, undefined, "", 0, null]);
  assert.deepEqual(items.map(({ props }) => props.of), ["question"]);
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
  const crowd = (messages) => put("c", "crowd", { messages });
  draw([crowd(1)]);
  assert.ok(run() <= 3, "nothing happened yet");
  for (const facts of [[crowd(2)], [crowd(2), put("r", "raid", { viewers: 9 })], [crowd(2), vote(), job("a", "working")], [crowd(2)]]) {
    painted = 0;
    draw(facts);
    const drew = run();
    assert.ok(drew > 5 && drew < 600, `${drew} frames`);
    assert.ok(painted > 0);
    wake();
    assert.ok(run() <= 1, "at rest");
  }
  const lamps = place("lamps");
  lamps.touch(lamps.ends()[1], 40);
  wake();
  assert.ok(run() < 600);
});
