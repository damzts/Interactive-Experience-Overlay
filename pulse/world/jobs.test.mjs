import assert from "node:assert/strict";
import { test } from "node:test";
import steps, { kinds } from "./components/job-steps/job-steps.js";
import rings from "./components/job-rings/job-rings.js";

const job = (id, state, more = {}) => ({ id, kind: "job", live: true, props: { who: id, what: "make it", note: "", state, used: null, ...more } });
const see = (look, ...facts) => {
  const { drawn, until } = look(facts, 0);
  assert.equal(until, Infinity);
  return drawn.map(({ props }) => props);
};
const texts = ({ steps }) => steps.map(({ text }) => text);

test("each note becomes a step, and the result closes the line", () => {
  const look = steps();
  assert.deepEqual(texts(see(look, job("a", "starting"))[0]), ["make it"]);
  see(look, job("a", "working", { note: "read" }));
  see(look, job("a", "working", { note: "read" }));
  assert.deepEqual(texts(see(look, job("a", "working", { note: "test", used: 0.4 }))[0]), ["make it", "read", "test"]);
  const [end] = see(look, job("a", "done", { what: "Made.", read_seconds: 9 }));
  assert.deepEqual([texts(end), end.ended, end.scroll_seconds], [["make it", "read", "test", "Made."], true, 9]);
});

test("a job that is taken up again begins a new line, with other keys", () => {
  const look = steps();
  const [one] = see(look, job("a", "working", { note: "read" }));
  see(look, job("a", "done", { what: "Made." }));
  const [two] = see(look, job("a", "working", { what: "now blue", note: "read" }));
  assert.deepEqual(texts(two), ["now blue", "read"]);
  assert.notEqual(two.steps[1].key, one.steps[1].key);
});

test("only the last steps have room, what was asked stays, and with many jobs each is its last step", () => {
  const look = steps();
  for (let i = 0; i < 20; i++) see(look, job("a", "working", { note: `n${i}` }));
  assert.deepEqual(texts(see(look, job("a", "working", { note: "n19" }))[0]), ["make it", "n15", "n16", "n17", "n18", "n19"]);
  assert.deepEqual(texts(see(look, job("a", "working"), job("b", "working"))[0]), ["make it", "n18", "n19"]);
  assert.deepEqual(texts(see(look, ...["a", "b", "c"].map((id) => job(id, "working")))[0]), ["make it", "n19"]);
  const many = see(look, ...["a", "b", "c", "d", "e", "f", "g"].map((id) => job(id, "working")));
  assert.equal(many.length, 5);
  assert.deepEqual(many.map((one) => one.steps.length).sort(), [0, 1, 1, 1, 1]);
  assert.equal(many.at(-1).title, "+3");
});

test("a page that comes when a job is over tells only the result", () => {
  assert.deepEqual(texts(see(steps(), job("a", "failed", { what: "No." }))[0]), ["No."]);
});

test("a ring is as full as the limit is used, turns while that is not known, and closes with a mark", () => {
  const ring = (state, used) => { const [{ part, turns, inside }] = see(rings(), job("a", state, { used })); return [part, turns, inside]; };
  assert.deepEqual(ring("working", 0.42), [0.42, false, "42%"]);
  assert.deepEqual(ring("working", 7), [1, false, "100%"]);
  assert.deepEqual(ring("starting", null), [0.25, true, ""]);
  assert.deepEqual(ring("done", 0.42), [1, false, "✓"]);
  assert.deepEqual(ring("failed", 0.42), [0.42, false, "✕"]);
  const many = see(rings(), ..."abcdefg".split("").map((id) => job(id, "working")));
  assert.deepEqual([many.length, many.at(-1).inside, many.at(-1).words], [5, "+3", null]);
});

test("nonsense stops nothing", () => {
  for (const look of [steps(), rings()]) assert.equal(see(look, { id: "x", kind: "job", props: {} }, job("a", "working", { used: "x", note: 7, what: null })).length, 2);
});

test("words are only text, and a redraw keeps the elements", (t) => {
  const el = (tag) => ({ tag, dataset: {}, style: {}, children: [], own: "", get textContent() { return this.own + this.children.map((one) => one.textContent).join(""); }, set textContent(words) { this.own = words; },
    get firstChild() { return this.children[0]; }, get firstElementChild() { return this.children[0]; }, append(...more) { this.children.push(...more); }, replaceChildren(...all) { this.children = all; },
    toggleAttribute(name, on) { const key = name.slice(5); if (on) this.dataset[key] = ""; else delete this.dataset[key]; } });
  globalThis.document = { createElement: el };
  t.after(() => { delete globalThis.document; });
  const box = el("div"), draw = (note) => kinds.steps.default(box, { title: "<i>", tone: "working", jobs: 1, steps: [{ key: "asked", text: "<b>" }, ...note] });
  draw([]);
  const [first] = box.children[1].children, words = first.children[0].children[0];
  draw([{ key: "did-1", text: "read" }]);
  assert.deepEqual([box.children[1].children[0] === first, first.children[0].children[0] === words, words.textContent], [true, true, "<b>"]);
  assert.deepEqual(box.children[1].children.map(({ dataset }) => [dataset.at, "new" in dataset]), [["past", false], ["now", true]]);
});
