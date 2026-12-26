import assert from "node:assert/strict";
import { test } from "node:test";
import pieLook, { kinds as pie, shares } from "./components/vote-pie/vote-pie.js";
import raceLook, { kinds as race, places } from "./components/vote-race/vote-race.js";

const answers = (counts, won = -1) => counts.map((count, i) => ({ call: `!${i + 1}`, text: `a${i}`, count, won: i === won }));
const vote = (state, counts, won, more = {}) => ({ id: "v", kind: "vote", live: true, props: { question: "Which?", text: "told", note: "9 s left", seconds_left: 9, state, answers: answers(counts, won), ...more } });
const only = (make, fact) => { const { drawn, until } = make()([fact], 0); assert.equal(until, Infinity); assert.equal(drawn.length, 1); return drawn[0].props; };

test("the parts of the ring are the shares, and follow each other", () => {
  assert.deepEqual(shares(answers([2, 1, 1]), "open"), [{ start: 0, part: 50 }, { start: 50, part: 25 }, { start: 75, part: 25 }]);
  assert.ok(shares(answers([0, 0]), "open").every(({ part }) => part === 0), "nobody voted yet");
  assert.deepEqual(shares(answers([1, 5], 1), "done").map(({ part }) => part), [0, 100]);
  assert.ok(shares(answers([1, 0]), "failed").every(({ part }) => part === 0));
});

test("the time is in the ring, and the note only if it says more", () => {
  const open = only(pieLook, vote("open", [1, 0]));
  assert.deepEqual([open.middle, open.text], [9, ""]);
  assert.equal(only(pieLook, vote("open", [1, 0], -1, { note: "Faltan 2 votantes, quedan 9 s" })).text, "Faltan 2 votantes, quedan 9 s");
  assert.deepEqual(["done", "failed"].map((state) => { const { middle, text } = only(pieLook, vote(state, [1, 0], 0)); return [middle, text]; }), [["✓", "told"], ["✕", "told"]]);
});

test("nobody is through before it is decided, and each vote brings the first one closer", () => {
  const far = [1, 5, 50, 5000].map((count) => places(answers([count, 0]), "open")[0].far);
  assert.ok(far.every((one, i) => one < 1 && one > (far[i - 1] ?? 0)), String(far));
  const [lost, won] = places(answers([5, 5], 1), "done");
  assert.ok(won.far === 1 && won.first && lost.far < 1 && !lost.first, "a tie that was drawn has one winner");
});

test("in a tie all of them are in front, and without votes nobody is", () => {
  assert.deepEqual(places(answers([2, 1, 2]), "open").map(({ first }) => first), [true, false, true]);
  assert.deepEqual(places(answers([0, 0]), "open"), [{ far: 0, first: false }, { far: 0, first: false }]);
  assert.ok(places(answers([1, 0]), "failed").every(({ far, first }) => far < 1 && !first));
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  const broken = { id: "x", kind: "vote", props: { state: "open" } };
  for (const make of [pieLook, raceLook]) {
    assert.equal(make()([broken, vote("open", [1, 0])], 0).drawn.length, 1);
    assert.deepEqual(make()([vote("open", ["x", null])], 0).drawn.length, 1);
    assert.deepEqual(make()([], 0).drawn, []);
  }
});

test("both leave softly", () => assert.ok(pie.pie.LEAVE_MS && race.race.LEAVE_MS));
