import assert from "node:assert/strict";
import { test } from "node:test";
import { drawn, fill } from "./drawn.js";
import { way } from "./kinds/trend.js";
import { left } from "./kinds/timer.js";
import { short } from "./kinds/number.js";

const props = (table, body, now = 0) => {
  const { look, kinds } = drawn({ shows: "it", ...table });
  const all = look([{ id: "one", kind: "it", props: body }, { id: "other", kind: "for-others", props: {} }], now).drawn;
  assert.equal(all.length, 1, "only its own kind");
  assert.ok(kinds[all[0].kind].default, all[0].kind);
  return all[0].props;
};

test("a value of the fact goes where its name is, and what is not there is nothing", () => {
  const body = { a: 5, b: { c: "x" }, list: [1], none: null, zero: 0 };
  assert.equal(fill("{a}", body), 5, "it stays a number");
  assert.deepEqual(fill("{list}", body), [1]);
  assert.equal(fill("{a} of {b.c}, {gone}{none}{b}{zero}", body), "5 of x, 0");
  for (const text of ["{gone}", "{b.gone.more}", "{constructor}", "{b.toString}"]) assert.equal(fill(text, body), undefined, text);
  assert.equal(fill(40, body), 40);
});

test("each shape fits facts that have nothing to do with each other", () => {
  assert.partialDeepStrictEqual(props({ as: "number", title: "Room", value: "{celsius}", unit: "°C" }, { celsius: 21 }), { title: "Room", value: 21, unit: "°C" });
  assert.partialDeepStrictEqual(props({ as: "number", title: "{name}", value: "{hp.now}", most: "{hp.full}" }, { name: "Boss", hp: { now: 3, full: 9 } }), { title: "Boss", value: 3, most: 9 });
  assert.partialDeepStrictEqual(props({ as: "text", text: "{song} by {artist}" }, { song: "A", artist: "B" }), { text: "A by B" });
  const rows = (table, body) => props({ as: "list", at_most: 2, ...table }, body).rows;
  assert.deepEqual(rows({ rows: "{players}", text: "{name}", value: "{points}" }, { players: [{ name: "Ana", points: 3 }, { name: "Bo", points: 1 }, { name: "Cy", points: 0 }] }), [{ text: "Ana", value: 3 }, { text: "Bo", value: 1 }]);
  assert.deepEqual(rows({ rows: "{todo}", text: "- {it}" }, { todo: ["milk"] }), [{ text: "- milk", value: undefined }]);
  assert.deepEqual(rows({ rows: "{score}", text: "{key}", value: "{value}" }, { score: { Blue: 2, Red: 0 } }), [{ text: "Blue", value: 2 }, { text: "Red", value: 0 }]);
  for (const nothing of [{}, { players: null }, { players: 5 }]) assert.deepEqual(rows({ rows: "{players}", text: "{it}" }, nothing), []);
});

test("a trend has the points of its last minutes, and one for each time that it was said", () => {
  const { look } = drawn({ shows: "it", as: "trend", value: "{v}", minutes: 1 });
  const say = (body, now) => look([{ id: "one", kind: "it", props: body }], now).drawn[0].props.points;
  const first = { v: 1 };
  assert.deepEqual(say(first, 0), [[0, 1]]);
  assert.deepEqual(say(first, 10_000), [[0, 1]], "the page drew again, and nothing was said");
  assert.deepEqual(say({ v: 1 }, 20_000), [[0, 1], [20_000, 1]]);
  assert.deepEqual(say({ v: "?" }, 30_000), [[0, 1], [20_000, 1]], "that is no number");
  assert.deepEqual(say({ v: 4 }, 70_000), [[20_000, 1], [70_000, 4]]);
  let points;
  for (let now = 100_000; now < 200_000; now += 50) points = say({ v: now }, now);
  assert.ok(points.length > 100 && points.length <= 480, `${points.length} points`);
  assert.equal(points.at(-1)[1], 199_950, "the newest is always there");
});

test("a trend fills its box, and one that never changes is a line in the middle", () => {
  assert.equal(way([[0, 5], [100, 10]], 100), "M0.0 30.0L100.0 0.0");
  assert.equal(way([[0, 5], [100, 10]], 100, 0, 10), "M0.0 15.0L100.0 0.0");
  assert.equal(way([[0, 7], [50, 7]], 100), "M50.0 15.0L100.0 15.0");
  assert.equal(way([], 100), "");
});

test("a timer goes to a moment or on from one, however that is written", () => {
  assert.equal(left(61_000, undefined, 0), "1:01");
  assert.equal(left(1, undefined, 0), "0:01");
  assert.equal(left(0, undefined, 5_000), "0:00", "it is over");
  assert.equal(left(undefined, 0, 3_725_900), "1:02:05");
  assert.equal(left("1970-01-01T00:00:10Z", undefined, 0), "0:10");
  assert.equal(left("soon", undefined, 0), "");
  assert.equal(left(undefined, undefined, 0), "", "the fact has no such value");
});

test("a number is as short as one can read it", () => {
  assert.deepEqual([21.34567, 5, "5", undefined, null, {}].map(short), ["21.35", "5", "5", "", "", ""]);
});
