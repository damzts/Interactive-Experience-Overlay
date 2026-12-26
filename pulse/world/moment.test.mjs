import assert from "node:assert/strict";
import { test } from "node:test";
import make, { kinds } from "./components/moment/moment.js";
import { empty, reduce } from "./reduce.js";

const LEAVE_MS = kinds.moment.LEAVE_MS;
const raid = (viewers) => ({ kind: "raid", props: { viewers } });
const vote = (state, won = state === "done") => ({ kind: "vote", props: { state, question: "Weather?", answers: [{ text: "Sun", won: false }, { text: "Rain", won }] } });
const job = (state, what = "Fixed it.") => ({ kind: "job", props: { who: "coder", what, state } });

/** The page with only this component. Facts are given by id. */
function page() {
  const look = make();
  let state = empty(), last;
  const at = (now) => {
    last = look([...state.props.values()], now);
    assert.ok(last.drawn.length <= 1, "one at a time");
    assert.ok(last.until > now, "the page would draw without end");
    return last.drawn[0]?.props.title;
  };
  const hear = (now, frame) => { state = reduce(state, frame, now); return at(now); };
  return {
    at,
    put: (now, id, fact) => hear(now, { t: "signal", topic: "stage.put", body: { id, ...fact } }),
    remove: (now, id) => hear(now, { t: "signal", topic: "stage.remove", body: { id } }),
    snapshot: (now, facts) => hear(now, { t: "stage", props: Object.entries(facts).map(([id, fact]) => ({ id, ...fact })) }),
    get last() { return last; },
  };
}

test("a raid, a vote that is won and a job that is done are told, each in its words", () => {
  const told = (fact) => { const one = page(); one.put(0, "a", fact); return one.last.drawn.map(({ props }) => props); };
  assert.deepEqual(told(raid(40)), [{ of: "raid", title: "+40", text: "" }]);
  assert.deepEqual(told(vote("done")), [{ of: "vote", title: "Rain", text: "Weather?" }]);
  assert.deepEqual(told(job("done", "\nFixed it.\nA long report.")), [{ of: "job", title: "coder", text: "Fixed it." }]);
  for (const none of [raid(0), vote("open"), vote("failed"), vote("done", false), job("starting"), job("working"), job("failed")]) assert.deepEqual(told(none), []);
});

test("it goes by itself while the fact stays, and other signals neither bring it back nor make it longer", () => {
  const one = page();
  assert.equal(one.put(1000, "a", raid(40)), "+40");
  const { until } = one.last;
  assert.equal(one.put(3000, "b", job("working")), "+40");
  assert.equal(one.last.until, until);
  assert.equal(one.at(until - 1), "+40");
  assert.equal(one.at(until), undefined);
  assert.equal(one.last.until, Infinity);
  assert.equal(one.put(until + 9000, "a", raid(40)), undefined);
});

test("what was there when the page loaded is no news, until it changes", () => {
  const one = page();
  assert.equal(one.snapshot(0, { a: raid(40), b: job("done"), c: job("working"), d: vote("open") }), undefined);
  assert.equal(one.put(10, "a", raid(40)), undefined);
  assert.equal(one.put(20, "c", job("done")), "coder");
  assert.equal(one.at(one.last.until), undefined);
  assert.equal(one.put(9000, "d", vote("done")), "Rain");
});

test("coming back after a lost connection shows nothing again, and lets the current one end in its time", () => {
  const one = page();
  one.put(0, "a", raid(40));
  const { until } = one.last;
  assert.equal(one.snapshot(1000, { a: raid(40) }), "+40");
  assert.equal(one.last.until, until);
  assert.equal(one.at(until), undefined);
  assert.equal(one.snapshot(20_000, { a: raid(40) }), undefined);
  // It went by its own time while the hub was away, and the hub still has it.
  one.remove(30_000, "a");
  assert.equal(one.snapshot(31_000, { a: raid(40), b: raid(7) }), undefined);
});

test("two at once are told in turn, and the second waits until the first has left", () => {
  const one = page();
  one.put(0, "a", raid(40));
  assert.equal(one.put(100, "b", vote("done")), "+40");
  const { until } = one.last;
  assert.equal(one.at(until), undefined);
  assert.equal(one.last.until, until + LEAVE_MS);
  assert.equal(one.at(one.last.until), "Rain");
  assert.equal(one.at(one.last.until), undefined);
  assert.equal(one.last.until, Infinity);
});

test("of very many only the newest wait, and what the hub took away is not told", () => {
  const one = page();
  for (let i = 1; i <= 9; i++) one.put(i, `r${i}`, raid(i));
  assert.equal(one.remove(50, "r8"), "+1");
  assert.equal(one.remove(60, "r1"), undefined, "the current one goes with its fact");
  const seen = [];
  while (one.last.until < Infinity) seen.push(one.at(one.last.until));
  assert.deepEqual(seen.filter(Boolean), ["+7", "+9"]);
});

test("a job that is taken up again and done again is news again", () => {
  const one = page();
  one.put(0, "a", job("done"));
  assert.equal(one.put(10_000, "a", job("working")), undefined);
  assert.equal(one.put(20_000, "a", job("done")), "coder");
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  const one = page();
  assert.equal(one.put(0, "a", { kind: "vote", props: { state: "done" } }), undefined);
  assert.equal(one.put(1, "b", raid(3)), "+3");
});

test("words of others are only text, and a redraw keeps the elements", (t) => {
  const el = (tag) => ({ tag, dataset: {}, children: [], textContent: "", style: { setProperty(name, value) { this[name] = value; } },
    get firstChild() { return this.children[0]; }, append(...more) { this.children.push(...more); } });
  globalThis.document = { createElement: el };
  t.after(() => { delete globalThis.document; });
  const box = el("div"), draw = () => kinds.moment.default(box, { of: "vote", title: "<img>", text: "<b>" });
  draw();
  const before = [...box.children];
  draw();
  assert.deepEqual(box.children.map(({ tag, textContent }) => [tag, textContent]), [["b", "<img>"], ["p", "<b>"]]);
  assert.ok(box.children.every((one, i) => one === before[i]));
  assert.equal(box.style["--letters"], "5");
  assert.ok(!("innerHTML" in box));
});
