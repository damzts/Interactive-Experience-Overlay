import assert from "node:assert/strict";
import { test } from "node:test";
import { drawing, HOME, HOUSES } from "./components/street/houses.js";
import { layout, plan, taken } from "./components/street/plan.js";
import make from "./components/street/street.js";

const NOTHING = { subs: 0, follows: 0, raids: 0, jobs: 0, votes: 0 };
/** A tall canvas, the usual one, a very wide one, and a source that is too small. */
const WIDTHS = [18, 56.25, 177.8, 316];
const what = (ids) => [...ids].map((id) => id.split("-")[0]).sort();
const news = (from, to) => what([...to].filter((id) => !from.has(id)));

test("the houses stand from one edge to the other and do not touch, and a lamp stands between two", () => {
  for (const width of WIDTHS.slice(1)) {
    const { lots, lamps } = layout(width);
    assert.ok(Math.abs(lots.at(-1).x + lots.at(-1).w + lots[0].x - width) < 0.01, `${width}`);
    for (const [i, { x, w }] of lots.slice(0, -1).entries()) assert.ok(x + w + 0.5 < lots[i + 1].x, `${i} of ${width}`);
    for (const x of lamps) assert.ok(lots.every((lot) => x < lot.x - 0.9 || x > lot.x + lot.w + 0.9), `a lamp at ${x} of ${width}`);
    assert.equal(lots[HOME].name, "home");
  }
  for (const none of [0, NaN, Infinity]) assert.ok(layout(none).lots.length > HOME, "a page without a size does not hang");
});

test("an evening begins with a few dark roofs, and each thing brings its own", () => {
  const street = layout(177.8), dark = plan(NOTHING, street);
  assert.deepEqual(new Set(what(dark)), new Set(["house"]));
  assert.ok(dark.has(`house-${HOME}`) && dark.size > 3 && dark.size < street.lots.length / 2, `${dark.size}`);
  for (const [name, brings] of Object.entries({ subs: "pane", follows: "lamp", raids: "flag", jobs: "stack", votes: "vane" })) {
    assert.deepEqual(news(dark, plan({ ...NOTHING, [name]: 1 }, street)), [brings], name);
  }
  assert.deepEqual(news(dark, plan({ ...NOTHING, subs: 2 }, street)), ["house", "pane", "pane"], "and in time one more house");
});

test("the same counts give the same street, nothing goes out when a count goes up, and nothing is there without its house", () => {
  for (const width of WIDTHS) {
    const street = layout(width);
    let counts = NOTHING, before = new Set();
    for (let i = 0; i < 400; i++) {
      const name = Object.keys(NOTHING)[i % 5];
      counts = { ...counts, [name]: Math.min(9_999, counts[name] + 1 + Math.floor((i * i) / 90)) };
      const now = plan(counts, street);
      assert.deepEqual(now, plan({ ...counts }, layout(width)));
      for (const id of before) assert.ok(now.has(id), `${id} went out at ${JSON.stringify(counts)}`);
      for (const id of now) assert.ok(id.startsWith("lamp") || now.has(`house-${id.split("-")[1]}`), `${id} has no house`);
      before = now;
    }
    const all = new Set([...drawing(street, width).matchAll(/data-id="([^"]+)"/g)].map((m) => m[1]));
    assert.deepEqual(before, all, "in the end all of it is there");
  }
});

test("most stand for one each, and later ones for several", () => {
  assert.deepEqual([0, 1, 60, 61, 65, 1_000_000].map((count) => taken(count, 100)), [0, 1, 60, 60, 61, 100]);
  assert.equal(taken(7, 0), 0);
});

test("it is drawn without a mistake, and stays below the captions", () => {
  for (const width of WIDTHS) assert.doesNotMatch(drawing(layout(width), width), /NaN|undefined/);
  for (const [name, { stack = [0, 0], top = [0, 0] }] of Object.entries(HOUSES)) assert.ok(Math.min(stack[1], top[1]) >= -4.1, name);
});

test("one light is on for all who talk or think, and none without them", () => {
  const fact = (id, kind, props) => ({ id, kind, props, live: true });
  const evening = fact("evening", "evening", NOTHING);
  const drawn = (...facts) => make()(facts, 0).drawn.map(({ id }) => id);
  assert.deepEqual(drawn(evening), ["evening"]);
  assert.deepEqual(drawn(fact("speaker-ene", "speaker", { talking: true }), fact("speaker-kaz", "speaker", {}), evening), ["evening", "home"]);
  for (const counts of [{}, { subs: "many" }, { subs: -4, raids: null }]) assert.deepEqual(plan(counts, layout(56)), plan(NOTHING, layout(56)), "what cannot be read is nothing");
});
