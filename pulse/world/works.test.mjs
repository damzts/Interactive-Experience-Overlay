import assert from "node:assert/strict";
import { test } from "node:test";
import thoughts from "./components/work-thought/work-thought.js";
import sign from "./components/work-sign/work-sign.js";

const work = (text, title = "reply", id = "a", live = true) => ({ id, kind: "work", live, props: { work: "reply", title, text, note: "Claude is answering" } });
/** From the back to the front. */
const told = (look, ...facts) => look(facts, 0).drawn.map(({ props }) => props.text);

test("a new thought comes in front, and only two before it stay", () => {
  const look = thoughts();
  assert.deepEqual(told(look, work("one")), ["one"]);
  assert.deepEqual(told(look, work("one")), ["one"], "said again is not new");
  assert.deepEqual(told(look, work("two")), ["one", "two"]);
  const before = look([work("two")], 0).drawn.map(({ id }) => id);
  const { drawn, until } = look([work("three")], 0);
  assert.deepEqual(drawn.map(({ props }) => props), [{ text: "one", back: 2 }, { text: "two", back: 1 }, { text: "three", back: 0 }]);
  assert.deepEqual(drawn.slice(0, 2).map(({ id }) => id), before, "each keeps its element");
  assert.equal(until, Infinity);
  assert.deepEqual(told(look, work("four")), ["two", "three", "four"]);
});

test("the end of a work takes all of its thoughts, and the next begins without them", () => {
  const look = thoughts();
  told(look, work("one"));
  told(look, work("two"));
  assert.deepEqual(told(look), []);
  assert.deepEqual(told(look, work("three")), ["three"]);
});

test("of two works, what each thinks now is before all that was", () => {
  const look = thoughts();
  told(look, work("a1"), work("b1", "recap", "b"));
  told(look, work("a2"), work("b1", "recap", "b"));
  assert.deepEqual(told(look, work("a3"), work("b1", "recap", "b")), ["a2", "b1", "a3"]);
  assert.deepEqual(told(look, work("a3")), ["a1", "a2", "a3"]);
});

test("a work that may not be told has no words, and what was told before is gone", () => {
  const look = thoughts();
  told(look, work("one"));
  assert.deepEqual(told(look, work("", "")), [""]);
  assert.deepEqual(told(look, work("two")), ["two"]);
});

test("a page that was opened late shows the thought without its entrance, and the next one with it", () => {
  const look = thoughts();
  assert.deepEqual(look([work("one", "reply", "a", false)], 0).drawn.map(({ live }) => live), [false]);
  assert.deepEqual(look([work("two", "reply", "a", false)], 0).drawn.map(({ live }) => live), [false, true]);
});

test("the sign says the kind of work and never the thought", () => {
  const { drawn, until } = sign()([work("a secret"), work("", "", "b")], 0);
  assert.deepEqual(drawn.map(({ id, props }) => [id, props]), [["a", { title: "reply" }], ["b", { title: "" }]]);
  assert.equal(until, Infinity);
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  for (const make of [thoughts, sign]) {
    const { drawn } = make()([{ id: "x", kind: "work", props: null }, { id: "y", kind: "work", props: {} }, work("one")], 0);
    assert.ok(drawn.some(({ id }) => id.startsWith("a")));
  }
});
