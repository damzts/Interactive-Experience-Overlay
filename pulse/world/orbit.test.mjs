import assert from "node:assert/strict";
import { test } from "node:test";
import { kinds, orbit, parts, shares } from "./kinds/orbit/look.js";
import { MOST, RAIDERS, STAYS_MS, swarm } from "./kinds/orbit/motes.js";

const fact = (id, kind, props) => ({ id, kind, props, live: true });
const see = (role, facts, look = orbit(role)()) => {
  const { drawn, until } = look(facts, 0);
  assert.equal(until, Infinity);
  for (const one of drawn) assert.ok(kinds[one.kind] && parts.includes(one.part), one.id);
  assert.equal(new Set(drawn.map(({ id }) => id)).size, drawn.length, "each has an id of its own");
  return Object.fromEntries(drawn.map((one) => [one.id, one.props]));
};
const job = (id, state, used) => fact(id, "job", { who: id, what: "Fixed it.", note: "", state, used });
const vote = (state, counts, won = -1) => fact("vote", "vote", { state, question: "Weather?", text: "", note: "", answers: counts.map((count, i) => ({ call: `!${i + 1}`, text: "a", count, won: i === won })) });

test("without news there is only the core and what circles it", () => {
  assert.deepEqual(Object.keys(see("crowd", [])), ["motes", "core"]);
  assert.deepEqual(Object.keys(see("vote", [])), [], "and only for chat");
});

test("a job is a ring as full as its limit is used, full when it is done, and it turns while that is not known", () => {
  const ring = (state, used) => see("job", [job("j", state, used)])["ring-j"];
  assert.deepEqual([ring("working", 0.4).arcs[0].part, ring("working", 0.4).turns], [0.4, false]);
  assert.equal(ring("working", 7).arcs[0].part, 1);
  assert.equal(ring("starting", null).turns, true);
  assert.equal(ring("done", 0.4).arcs[0].part, 1);
  assert.deepEqual([ring("failed", null).state, ring("failed", null).turns], ["failed", false]);
});

test("a job keeps its ring when another goes, and the next one takes the free ring", () => {
  const look = orbit("job")(), [a, b, c] = ["a", "b", "c"].map((id) => job(id, "working", 0.1));
  const first = see("job", [a, b], look);
  assert.notEqual(first["ring-a"].r, first["ring-b"].r);
  assert.equal(see("job", [b], look)["ring-b"].r, first["ring-b"].r);
  const next = see("job", [b, c], look);
  assert.equal(next["ring-c"].r, first["ring-a"].r);
  assert.equal(next["job-c"].slot, 0);
  const many = Object.entries(see("job", Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working", 0.1)))).filter(([id]) => id.startsWith("ring-"));
  assert.equal(new Set(many.map(([, { r }]) => r)).size, 3, "no more jobs than rings, and none on another");
});

test("the arcs of a vote fill the ring, and in the end the winner has all of it", () => {
  const parts = (one) => shares(one.props.answers, one.props.state).map(({ part }) => part);
  const open = parts(vote("open", [5, 3, 0]));
  assert.ok(Math.abs(open.reduce((sum, one) => sum + one) - 1) < 1e-9 && open[0] > open[1] && open[2] > 0);
  assert.deepEqual(parts(vote("done", [5, 3, 0], 0)), [1, 0, 0]);
  assert.deepEqual(parts(vote("failed", [0, 0])), [0, 0]);
  assert.equal(see("vote", [vote("done", [5, 3], 0)]).vote.rows.length, 1);
});

test("the core says what was used, and how many came while a raid is there", () => {
  const usage = fact("u", "usage", { cost: "$0.42", tokens: "31k" }), raid = fact("r", "raid", { viewers: 42 });
  assert.deepEqual(see("cost", [usage]).core, { name: "orbit-cost", large: "$0.42", raid: false, works: false });
  assert.equal(see("cost", [usage]).u.title, "", "it is not told twice");
  assert.deepEqual(see("raid", [usage, raid]).core, { name: "orbit-raid", large: "+42", raid: true, works: false });
  assert.equal(see("crowd", [fact("w", "work", { work: "reply", title: "", text: "", note: "" })]).core.works, true);
});

test("of several jobs what ended is large", () => {
  const seen = see("job", [job("a", "working", 0), job("b", "done", 0)]);
  assert.deepEqual([seen["job-a"].small, seen["job-b"].small], [true, false]);
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.deepEqual(see("vote", [fact("v", "vote", { state: "open" })]), {});
  assert.deepEqual(see("raid", [fact("r", "raid", { viewers: "x" })]), {});
  assert.equal(see("crowd", [fact("c", "crowd", {})]).core.large, "");
  assert.equal(see("job", [job("j", "working", "x")])["ring-j"].turns, true);
});

test("a mote for each message, never too many, and after a silence nothing moves", () => {
  const all = swarm();
  const run = (from, to, wet = 0) => { let last; for (let now = from; now <= to; now += 16) { last = all.step(0.016, now, wet);
    for (const { x, y, size } of last.seen) assert.ok(Math.hypot(x, y) + 2.7 * size < 100); } return last; };
  all.hear({ messages: 50, raid: "", viewers: 0 }, 0);
  assert.equal(run(0, 100).seen.length, 0, "a page that was opened later knows nobody");
  all.hear({ messages: 51, raid: "", viewers: 0 }, 100);
  assert.equal(run(100, 200).seen.length, 1);
  all.hear({ messages: 500, raid: "a", viewers: 900 }, 200);
  assert.equal(run(200, 3000).seen.length, MOST + RAIDERS);
  assert.ok(run(3000, 6000, 1).drops.length > 0, "they drip in the wet");
  all.hear({ messages: 500, raid: "", viewers: 0 }, 6000);
  assert.equal(run(6000, 8000).seen.length, MOST, "a raid goes with its fact");
  const { seen, drops } = run(8000, STAYS_MS + 2000);
  assert.deepEqual([seen, drops], [[], []]);
});

test("a voice moves the edge of the core, which comes to rest and then draws no frame", async (t) => {
  const frames = [], path = { setAttribute(_, value) { this.d = value; } };
  const [before, words] = [globalThis.requestAnimationFrame, {}];
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => { globalThis.requestAnimationFrame = before; });
  let now = performance.now();
  const run = () => { for (let i = 0; i < 2000; i++) { const f = frames.shift(); if (!f) return i; f((now += 16)); } return Infinity; };
  const el = { isConnected: true, dataset: {}, style: { setProperty() {} }, firstChild: null, querySelector: (what) => (what === "b" ? words : path), toggleAttribute() {} };
  const { place, wake } = await import("./kit.js");
  kinds.core.default(el, { name: "core", large: "<b>" });
  assert.equal(words.textContent, "<b>");
  assert.ok(run() <= 2);
  const still = path.d, core = place("core");
  core.touch(core.ends()[1] - 4, 60);
  wake();
  frames.shift()((now += 16));
  assert.notEqual(path.d, still);
  const many = run();
  assert.ok(many > 20 && many < 900, `${many} frames`);
  assert.equal(path.d, still);
  assert.doesNotMatch(path.d, /NaN/);
});
