import assert from "node:assert/strict";
import { test } from "node:test";
import { kinds, parts, receipt } from "./kinds/receipt/look.js";
import { WIDE, bars } from "./kinds/receipt/code.js";
import { strokes } from "./kinds/receipt/slip.js";

const fact = (id, kind, props) => ({ id, kind, props });
const vote = (state) => fact("v", "vote", { state, question: "Weather?", text: "Type !1", note: "9 s", answers: [{ call: "!1", text: "sun", count: 1, won: false }, { call: "!2", text: "rain", count: 4, won: state === "done" }] });
const job = (id, state) => fact(id, "job", { who: "coder", what: "Fix it.", note: "", state, used: 0.4 });
const caption = (by) => fact("c", "caption", { by, text: "hi", who: { id: "ene", name: "Ene" } });

const look = (role, ...facts) => receipt(role)()(facts, 0);
const slips = (role, ...facts) => look(role, ...facts).drawn.filter(({ part }) => part === "news");
const told = (role, ...facts) => slips(role, ...facts).map(({ id }) => id);

test("without anything to print there is no printer", () => {
  assert.deepEqual(look("vote"), { drawn: [], until: Infinity });
});

test("the paper of chat has the sum above the bars, and its light is on while Claude thinks", () => {
  const work = fact("w", "work", { work: "reply", title: "Thinking", text: "Hm" });
  const { drawn } = look("crowd", fact("m", "crowd", { messages: 3 }), fact("u", "usage", { title: "Claude", cost: "$1", tokens: "9k" }), work);
  assert.deepEqual(drawn.map(({ kind }) => kind), ["printer", "total", "code"]);
  assert.ok(drawn[0].props.busy && drawn.every(({ kind, part }) => kinds[kind] && parts.includes(part)));
  assert.equal(look("crowd", fact("m", "crowd", {})).drawn[1].props.messages, 0);
});

test("a voice is above what it says, the host has none, and the newest line of chat is on top", () => {
  assert.deepEqual(told("says", caption("persona")), ["wave", "says-says-c"]);
  assert.deepEqual(told("says", caption("host")), []);
  assert.deepEqual(told("chat", ...["a", "b"].map((id) => fact(id, "message", { name: id, text: "hi" }))), ["line-b", "line-a"]);
});

test("what ended is another slip, so it is printed anew at the top", () => {
  assert.deepEqual(told("job", job("a", "done"), job("b", "working")), ["job-a-end", "job-b"]);
  const [done] = slips("vote", vote("done"));
  assert.deepEqual([done.id, done.props.rows.map(({ text }) => text)], ["vote-v-end", ["rain"]]);
});

test("older slips are short, and there is no end of jobs", () => {
  const all = slips("job", ...Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working")));
  assert.deepEqual(all.map(({ props }) => props.small), [false, false, true, true]);
  assert.ok(all.some(({ props }) => props.title === "+6"));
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
  kinds.wave.default(el, { name: "receipt" });
  assert.ok(run() <= 1);
  assert.equal(path.d, "");
  for (let i = 1; i <= 60; i++) { place("receipt").touch(0, 80); wake(); assert.ok(run() < 20); }
  assert.equal(path.d.split("M").length - 1, kinds.wave.COLUMNS, "full paper moves on");
  assert.ok(!path.d.includes("NaN"));
});
