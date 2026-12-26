import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import make, { BARS, BAR_MS, kinds } from "./components/beat/beat.js";

const crowd = (messages) => [{ id: "crowd", kind: "crowd", props: { messages } }];
const bars = (look, messages, now) => look(crowd(messages), now).drawn[0].props.bars;

test("the first total is where it starts, and so is one that is lower than before", () => {
  const look = make(), quiet = Array(BARS).fill(0);
  assert.deepEqual(bars(look, 5_000, 0), quiet);
  assert.ok(bars(look, 5_001, 100)[0] > 0);
  const before = bars(look, 5_001, 200);
  assert.deepEqual(bars(look, 40, 300), before, "the hub started again");
  assert.ok(bars(look, 41, 400)[0] > before[0]);
  look([], 500);
  assert.deepEqual(bars(look, 900, 600), bars(look, 900, 700), "after a time without the fact it starts anew");
  for (const wrong of ["x", null, undefined, {}]) assert.ok(bars(look, wrong, 800).every(Number.isFinite));
});

test("the newest bar grows, and the row moves on with time only", () => {
  const look = make();
  bars(look, 0, 0);
  const one = bars(look, 1, 1_000)[0], two = bars(look, 2, 2_000)[0];
  assert.ok(two > one && one > 0);
  assert.deepEqual(look(crowd(2), 2_100), look(crowd(2), 2_200), "a signal about something else changes nothing");
  const next = look(crowd(2), 1_000 + BAR_MS).drawn[0].props;
  assert.deepEqual([next.turn, ...next.bars.slice(0, 3)], [1, 0, two, 0], "a bar begins with the first message after a silence");
});

test("one message is seen, a raid fits, and it changes no other bar", () => {
  const look = make();
  bars(look, 0, 0);
  const [one] = bars(look, 1, 0), later = bars(look, 5_001, BAR_MS);
  assert.ok(one > 0.15 && one < 0.4, `${one}`);
  assert.ok(later[0] > 0.9 && later[0] < 1 && later[1] === one);
});

test("in a silence it comes to rest, and the page is not asked again", () => {
  const look = make();
  assert.equal(look(crowd(7), 0).until, Infinity);
  let { until } = look(crowd(8), 50), times = 0;
  for (; until < Infinity && times < 1_000; times++) ({ until } = look(crowd(8), until));
  assert.equal(times, BARS);
  assert.deepEqual(bars(look, 8, 1e9), Array(BARS).fill(0));
  assert.equal(look(crowd(9), 1e9 + 5).until, 1e9 + 5 + BAR_MS, "it wakes up with a whole bar");
  assert.equal(look(crowd(9), 5e9).until, Infinity, "also when nobody looked for long");
});

/** Only what beat.js uses of an element. */
function element() {
  const set = {}, on = new Set(), children = [];
  return {
    set, on, children, append: (one) => children.push(one), style: { setProperty: (name, value) => { set[name] = value; } },
    toggleAttribute: (name, is) => (is ? on.add(name) : on.delete(name)),
  };
}

test("a bar keeps its element while it moves, and only the one that has sunk comes back at the right", (t) => {
  globalThis.document = { createElement: element };
  t.after(() => { delete globalThis.document; });
  const el = element(), draw = (turn, heights) => kinds.beat.default(el, { turn, bars: heights });
  const at = () => el.children.map(({ set }) => Number(set["--at"]));
  draw(0, [0.5]);
  const before = [...el.children], places = at();
  assert.deepEqual(places.toSorted((a, b) => a - b), Array.from({ length: BARS + 1 }, (_, i) => i));
  draw(1, [0, 0.5]);
  assert.deepEqual(el.children, before);
  assert.deepEqual(at(), places.map((place) => (place ? place - 1 : BARS)));
  const newest = el.children.filter(({ on }) => on.has("data-newest"));
  assert.deepEqual(newest.map(({ set }) => [set["--at"], set["--high"]]), [[String(BARS), "0.000"]]);
  assert.equal(before[places.indexOf(BARS)].set["--high"], "0.500", "its height goes with it");
});

test("it is still by itself, and has no colour of its own", () => {
  const read = (end) => readFileSync(new URL(`./components/beat/beat.${end}`, import.meta.url), "utf8");
  assert.doesNotMatch(read("js"), /innerHTML|animate|setTimeout|setInterval|innerWidth|innerHeight/);
  assert.doesNotMatch(read("css"), /animation|infinite|#[0-9a-f]{3,8}\b(?!\s*>)|\d(vw|vh|px)\b/);
});
