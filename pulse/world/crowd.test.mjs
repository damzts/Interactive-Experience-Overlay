import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import grid, { STEPS, STEP_MS, TILES, kinds as onGrid, tileOf } from "./components/crowd-grid/crowd-grid.js";
import jar, { COLUMNS, MOST, ROWS, STAYS_MS, kinds as onJar } from "./components/crowd-jar/crowd-jar.js";

const crowd = (messages) => [{ id: "crowd", kind: "crowd", props: { messages } }];
const propsOf = (look, messages, now) => look(crowd(messages), now).drawn[0].props;
/** How much there is to see of chat. */
const levels = {
  "crowd-grid": [grid, ({ lit }) => lit.filter(Boolean).length, TILES],
  "crowd-jar": [jar, ({ beads }) => beads.length, MOST],
};

for (const [name, [make, level, most]] of Object.entries(levels)) {
  const seen = (look, messages, now) => level(propsOf(look, messages, now));

  test(`${name}: the first total is where it starts, and so is one that is lower than before`, () => {
    const look = make();
    assert.equal(seen(look, 5_000, 0), 0);
    assert.equal(seen(look, 5_001, 10), 1);
    assert.equal(seen(look, 40, 20), 1, "the hub started again");
    assert.equal(seen(look, 41, 30), 2);
    assert.deepEqual(look([], 40), { drawn: [], until: Infinity });
    assert.equal(seen(look, 900, 50), 2);
    for (const wrong of ["x", null, undefined, {}]) assert.equal(seen(look, wrong, 60), 2);
  });

  test(`${name}: a raid fills it and no more, and one more message is still seen`, () => {
    const look = make();
    seen(look, 0, 0);
    assert.equal(seen(look, 1e6, 10), most);
    const before = JSON.stringify(propsOf(look, 1e6, 20));
    assert.equal(seen(look, 1e6 + 1, 30), most);
    assert.notEqual(JSON.stringify(propsOf(look, 1e6 + 1, 40)), before);
  });

  test(`${name}: in a silence it empties, comes to rest, and never asks for a moment that is past`, () => {
    const look = make();
    seen(look, 0, 0);
    let now = 5, { until } = look(crowd(1e6), now), times = 0, last = most;
    for (; until < Infinity && times < 1_000; times++) {
      assert.ok(until > now, `${until} after ${now}`);
      now = until;
      const next = look(crowd(1e6), now);
      assert.ok(level(next.drawn[0].props) <= last);
      [last, until] = [level(next.drawn[0].props), next.until];
    }
    assert.deepEqual([last, times < 100], [0, true]);
    assert.ok(look(crowd(1e6 + 1), 1e9).until > 1e9 + 1000, "it wakes up with a whole step");
    assert.equal(look(crowd(1e6 + 1), 9e9).until, Infinity, "also when nobody looked for long");
  });

  test(`${name}: it has no colour of its own and nothing that goes on for ever`, () => {
    const read = (end) => readFileSync(new URL(`./components/${name}/${name}.${end}`, import.meta.url), "utf8");
    assert.doesNotMatch(read("js"), /innerHTML|setInterval|requestAnimationFrame/);
    assert.doesNotMatch(read("css"), /infinite|#[0-9a-f]{3,8}\b(?![\s\w-]*[>{.i])|\d(vw|vh|px)\b/);
  });
}

test("the trail goes to and fro and jumps only from the last tile to the first", () => {
  const way = Array.from({ length: TILES }, (_, i) => tileOf(i));
  assert.equal(new Set(way).size, TILES);
  for (let i = 1; i < TILES; i++) assert.ok([1, 12].includes(Math.abs(way[i] - way[i - 1])), `${way[i - 1]} to ${way[i]}`);
});

test("a tile gets darker step by step, all at the same time", () => {
  const look = grid();
  propsOf(look, 0, 0);
  propsOf(look, 1, 0);
  propsOf(look, 2, STEP_MS + 1);
  const { lit, newest } = propsOf(look, 2, 2 * STEP_MS);
  assert.deepEqual([lit[0], lit[1], newest], [STEPS - 2, STEPS - 1, 1]);
});

test("the beads lie on each other without a hole, and the top is level", () => {
  const look = jar();
  propsOf(look, 0, 0);
  for (let i = 1, now = 0; i <= 200; i++) {
    const { beads } = propsOf(look, i, (now += i % 7 ? 300 : 9_000));
    const rows = Array.from({ length: COLUMNS }, (_, c) => beads.filter(({ column }) => column === c).map(({ row }) => row));
    for (const column of rows) assert.deepEqual(column, column.map((_, row) => row));
    const highs = rows.map(({ length }) => length);
    assert.ok(Math.max(...highs) <= ROWS && Math.max(...highs) - Math.min(...highs) <= 1, String(highs));
  }
});

test("a chat that is twice as fast stands about twice as high", () => {
  const after = (each) => {
    const look = jar();
    let beads = [];
    for (let i = 0; i * each < 4 * STAYS_MS; i++) ({ beads } = propsOf(look, i, i * each));
    return beads.length;
  };
  const [slow, fast] = [after(4_000), after(2_000)];
  assert.ok(slow >= 8 && fast >= 1.6 * slow && fast < MOST, `${slow} ${fast}`);
});

/** Only what the two use of an element. */
function element() {
  const set = {}, on = new Set(), children = [];
  const el = { set, on, children, dataset: {}, style: { setProperty: (name, value) => { set[name] = value; } },
    append: (one) => { one.remove = () => children.splice(children.indexOf(one), 1); children.push(one); },
    toggleAttribute: (name, is) => (is ? on.add(name) : on.delete(name)) };
  return el;
}

test("tiles and beads keep their elements, and a drained bead goes", (t) => {
  globalThis.document = { createElement: element };
  t.after(() => { delete globalThis.document; });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const field = element();
  onGrid.field.default(field, { lit: Array(TILES).fill(0), newest: -1 });
  const tiles = [...field.children];
  onGrid.field.default(field, { lit: Array(TILES).fill(STEPS), newest: 3 });
  assert.deepEqual([field.children.length, field.children.every((one, i) => one === tiles[i]), tiles[3].on.has("data-newest")], [TILES, true, true]);
  const glass = element(), bead = (id, row) => ({ id, column: 0, row });
  onJar.jar.default(glass, { beads: [bead(1, 0), bead(2, 1)] });
  const [, two] = glass.children;
  onJar.jar.default(glass, { beads: [bead(2, 0)] });
  onJar.jar.default(glass, { beads: [bead(2, 0)] });
  t.mock.timers.tick(5_000);
  assert.deepEqual([glass.children.length, glass.children[0] === two, two.set["--row"]], [1, true, "0"]);
});
