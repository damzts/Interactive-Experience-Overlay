import assert from "node:assert/strict";
import { test } from "node:test";
import make, { kinds, parts } from "./components/receipt/receipt.js";
import { WIDE, bars } from "./components/receipt/code.js";
import { strokes } from "./components/receipt/slip.js";

const fact = (id, kind, props) => ({ id, kind, props });
const vote = (state) => fact("v", "vote", { state, question: "Weather?", text: "Type !1", note: "9 s", answers: [{ call: "!1", text: "sun", count: 1, won: false }, { call: "!2", text: "rain", count: 4, won: state === "done" }] });
const job = (id, state) => fact(id, "job", { who: "coder", what: "Fix it.", note: "", state, used: 0.4 });
const question = fact("q", "question", { title: "Viewer", text: "Why?" });
const notice = fact("n", "notice", { title: "You can", text: "vote", soon: false });
const raid = fact("r", "raid", { viewers: 42 });
const caption = (by) => fact("c", "caption", { by, text: "hi" });

const look = (...facts) => make()(facts, 0);
const slips = (...facts) => look(...facts).drawn.filter(({ part }) => part === "news");
const told = (...facts) => slips(...facts).map(({ id }) => id);

test("without news there is only the printer, and nothing to wait for", () => {
  const { drawn, until } = look();
  assert.deepEqual(drawn.map(({ kind, props }) => [kind, props.busy]), [["printer", false]]);
  assert.equal(until, Infinity);
});

test("each fact is printed, and all that is drawn has a kind and a part", () => {
  const all = [fact("m", "crowd", { messages: 3 }), fact("u", "usage", { title: "Claude", cost: "$1", tokens: "9k" }), raid, vote("open"), job("j", "working"),
    fact("w", "work", { work: "reply", title: "Thinking", text: "Hm" }), question, notice, caption("persona")];
  const { drawn, until } = look(...all);
  assert.ok(drawn.every(({ kind, part }) => kinds[kind] && parts.includes(part)));
  assert.equal(new Set(drawn.map(({ id }) => id)).size, drawn.length);
  assert.deepEqual(drawn.map(({ kind }) => kind).sort(), ["code", "printer", "slip", "slip", "slip", "slip", "slip", "slip", "total", "voice", "wave"]);
  assert.equal(drawn[0].props.busy, true, "the light is on while Claude thinks");
  assert.equal(until, Infinity);
  assert.deepEqual(drawn.filter(({ part }) => part === "end").map(({ kind }) => kind), ["total", "code"], "the sum is above the bars");
});

test("the newest is on top, what waits for viewers stays above it, and the voice is above all", () => {
  assert.deepEqual(told(raid, job("j", "working")), ["job-j", "raid-r"]);
  assert.deepEqual(told(vote("open"), raid, notice, question, caption("persona")), ["wave", "question-q", "vote-v", "raid-r", "notice-n"]);
});

test("what ended is another slip, so it is printed anew at the top", () => {
  assert.deepEqual(told(job("a", "done"), job("b", "working"), vote("open")), ["job-a-end", "vote-v", "job-b"]);
  const [done] = slips(vote("done"));
  assert.deepEqual([done.id, done.props.rows.map(({ text }) => text)], ["vote-v-end", ["rain"]]);
});

test("older slips are short, and there is no end of jobs", () => {
  const all = slips(...Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working")));
  assert.deepEqual(all.map(({ props }) => props.small), [false, false, true, true]);
  assert.ok(all.some(({ props }) => props.title === "+6"));
});

test("the words of the host are not her voice, and nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.deepEqual(told(caption("host"), fact("v", "vote", {}), fact("r", "raid", {}), fact("x", "unknown", {}), notice), ["notice-n"]);
  assert.equal(look(fact("m", "crowd", {})).drawn[1].props.messages, 0);
});

test("a bar for each message, never wider than the paper needs", () => {
  assert.deepEqual([bars(0), bars(5).length], [[], 5]);
  for (const messages of [1, 40, 123_456]) {
    const all = bars(messages);
    assert.ok(all.at(-1)[0] + all.at(-1)[1] <= WIDE && all.length <= 40);
  }
  const [before, after] = [bars(500), bars(501)].map((all) => all.map(([, wide]) => wide));
  assert.deepEqual(after.slice(-9, -1), before.slice(-8), "a message keeps its bar");
});

test("a stroke is a vote until there are too many", () => {
  assert.deepEqual(strokes([5, 0, 1]), [5, 0, 1]);
  assert.deepEqual(strokes([150, 75, 1]), [15, 8, 1]);
  assert.deepEqual(strokes([]), []);
});

test("the voice is printed as it comes, and then no frame is drawn", async (t) => {
  const { place, wake } = await import("./kit.js");
  const frames = [], before = globalThis.requestAnimationFrame;
  globalThis.requestAnimationFrame = (f) => frames.push(f);
  t.after(() => { globalThis.requestAnimationFrame = before; });
  let now = performance.now();
  const run = () => { for (let i = 0; i < 500; i++) { const f = frames.shift(); if (!f) return i; f((now += 16)); } return Infinity; };
  const path = { setAttribute(_, d) { this.d = d; } };
  const el = { isConnected: true, dataset: {}, firstChild: null, innerHTML: "", querySelector: () => path };
  kinds.wave.default(el);
  assert.ok(run() <= 1);
  assert.equal(path.d, "");
  for (let i = 1; i <= 60; i++) { place("receipt").touch(0, 80); wake(); assert.ok(run() < 20); }
  assert.equal(path.d.split("M").length - 1, kinds.wave.COLUMNS, "full paper moves on");
  assert.ok(!path.d.includes("NaN"));
});
