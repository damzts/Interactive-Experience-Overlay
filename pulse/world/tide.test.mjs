import assert from "node:assert/strict";
import { test } from "node:test";
import { kinds, tide } from "./kinds/tide/look.js";
import { shrink } from "./kinds/tide/float.js";
import { swells } from "./kinds/tide/water.js";

const fact = (kind, props, id = kind) => ({ id, kind, props, live: true });
/** What a component for the first of these facts draws. */
const ROLES = { usage: "cost", notice: "hint", caption: "says" };
const told = (...facts) => tide(ROLES[facts[0]?.kind] ?? facts[0]?.kind ?? "crowd")()(facts, 0);
const seen = (...facts) => told(...facts).drawn.filter(({ kind }) => kind !== "back" && kind !== "water");
const water = (...facts) => told(...facts).drawn.find(({ kind }) => kind === "water").props;
const vote = (state, counts = [3, 1], won = -1) => fact("vote", { question: "Weather?", text: "Type !1 or !2", note: "9 s", state,
  answers: counts.map((count, i) => ({ call: `!${i + 1}`, text: ["Rain", "Wind"][i], count, won: i === won })) });
const job = (id, state, used = null) => fact("job", { who: id, what: "Fixed it.", note: "tests", state, used, read_seconds: null }, id);

test("the water is there without news, and nothing changes by itself", () => {
  const { drawn, until } = told();
  assert.deepEqual(drawn.map(({ kind }) => kind), ["back", "water"]);
  assert.equal(until, Infinity);
});

test("messages and a raid move the water, and a raid also floats", () => {
  assert.equal(water(fact("crowd", { messages: 7 })).messages, 7);
  const raid = fact("raid", { viewers: 42 });
  assert.equal(water(raid).swell.viewers, 42);
  assert.equal(water({ ...raid, live: false }).swell, undefined, "it was here before the page");
  assert.deepEqual(seen(raid).map(({ kind, props }) => [kind, props.title]), [["float", "+42"]]);
  assert.ok(swells(1) < swells(40) && swells(40) < swells(1000) && swells(1e9) <= 6);
});

test("each answer stands as high as its share, and only the winner stays", () => {
  const [question, ...answers] = seen(vote("open"));
  assert.deepEqual([question.props.title, question.props.note], ["Weather?", "9 s"]);
  assert.deepEqual(answers.map(({ id, props }) => [id, props.call, props.count, props.share]), [["vote-1", "!1", 3, 0.75], ["vote-2", "!2", 1, 0.25]]);
  assert.deepEqual(seen(vote("open", [0, 0])).slice(1).map(({ props }) => props.share), [0, 0]);
  assert.deepEqual(seen(vote("done", [3, 1], 0)).map(({ id }) => id), ["vote", "vote-1"]);
  assert.deepEqual(seen(vote("failed")).map(({ id }) => id), ["vote"]);
});

test("a job rises with its limit, and lies on the water when it ended", () => {
  const [one, two, done, failed] = seen(job("a", "working", 0.4), job("b", "starting"), job("c", "done", 0.9), job("d", "failed", 1)).map(({ props }) => props);
  assert.deepEqual([one.share, two.share, done.share, failed.share], [0.4, 0, 0, 0]);
  assert.deepEqual([one.tone, two.tone, done.tone, failed.tone], ["working", "working", "done", "failed"]);
  assert.ok(done.first < one.first, "what ended matters more");
  const many = seen(...Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working")));
  assert.equal(many.length, 4);
  assert.ok(many.some(({ props }) => props.title === "+6"));
});

test("work is a light, with words only if viewers may know them", () => {
  assert.deepEqual(seen(fact("work", { work: "reply", title: "", text: "", note: "" })), []);
  const both = [fact("crowd", { messages: 1 }), fact("work", { work: "reply", title: "Thinking", text: "A bridge", note: "" })];
  assert.deepEqual(seen(...both).map(({ kind }) => kind), ["glow"], "beside chat it is only the light");
  assert.deepEqual(seen(fact("work", { work: "reply", title: "Thinking", text: "A bridge", note: "" })).map(({ kind }) => kind), ["glow", "float"]);
  assert.deepEqual(seen(fact("usage", { usd: 0, cost: "", tokens: "31k" })).map(({ props }) => props.title), ["31k"]);
  assert.deepEqual(seen(fact("usage", { usd: 0, cost: "", tokens: "" })), []);
});

test("a question and a hint float, and only the voice of a persona is felt", () => {
  assert.equal(seen(fact("question", { title: "Cloud", text: "Why?" }))[0].props.tone, "asks");
  assert.equal(seen(fact("notice", { title: "You can", text: "call", soon: false }))[0].kind, "float");
  assert.deepEqual(seen(fact("caption", { by: "persona", text: "hi" })).map(({ kind, props }) => [kind, props.on ?? props.text]).sort(), [["float", "hi"], ["voice", "tide-says"]]);
  assert.deepEqual(seen(fact("caption", { by: "host", text: "hi" })), []);
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.deepEqual(seen(fact("vote", { state: "open" })), []);
  assert.deepEqual(seen(fact("raid", {}), fact("raid", { viewers: 3 }, "b")).map(({ props }) => props.title), ["+3"]);
});

test("without room the least important becomes small first, then goes, and one always stays", () => {
  const all = [{ large: 40, small: 10, first: 0 }, { large: 30, small: 10, first: 5 }, { large: 20, small: 20, first: 1 }];
  assert.deepEqual(shrink(all, 90), ["large", "large", "large"]);
  assert.deepEqual(shrink(all, 70), ["large", "small", "large"]);
  assert.deepEqual(shrink(all, 40), ["small", "small", "large"]);
  assert.deepEqual(shrink(all, 30), ["small", "out", "large"]);
  assert.deepEqual(shrink(all, 1), ["small", "out", "out"]);
});

test("the water moves for a message and a raid, comes to rest, and then draws no frame", async (t) => {
  const frames = [];
  let ms = performance.now();
  const before = [globalThis.requestAnimationFrame, globalThis.getComputedStyle];
  Object.assign(globalThis, { requestAnimationFrame: (f) => frames.push(f), getComputedStyle: () => ({ fontSize: "26px" }) });
  t.after(() => { [globalThis.requestAnimationFrame, globalThis.getComputedStyle] = before; });
  const { wake } = await import("./kit.js");
  const path = () => ({ setAttribute(name, value) { this[name] = value; } });
  const paths = [path(), path(), path()], behind = [path(), path()];
  const box = { clientWidth: 1770, clientHeight: 300, querySelectorAll: (what) => (what === ":scope > .back path" ? behind : []) };
  const el = { isConnected: true, dataset: {}, parentElement: box, querySelectorAll: () => paths };
  const run = () => { for (let i = 0; i < 3000; i++) { const f = frames.shift(); if (!f) return i; f((ms += 16)); } return Infinity; };
  const { default: draw } = kinds.water;
  const says = (props) => { draw(el, props); wake(); return run(); };
  assert.ok(says({ messages: 5 }) <= 2, "what came before the page is no news");
  const flat = paths[1].d;
  assert.ok(!flat.includes("NaN"));
  const drop = says({ messages: 6 });
  assert.ok(drop > 40 && drop < Infinity, `${drop} frames`);
  assert.equal(paths[1].d, flat);
  const swell = { of: "raid 40", viewers: 40 };
  const crosses = says({ messages: 6, swell });
  assert.ok(crosses > 250 && crosses < Infinity, `${crosses} frames`);
  assert.ok(says({ messages: 6, swell }) <= 2, "the same raid comes once");
});
