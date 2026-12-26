import assert from "node:assert/strict";
import { test } from "node:test";
import coinsLook, { kinds as onTable } from "./components/usage-coins/usage-coins.js";
import { MOST, STACKS, stacks } from "./components/usage-coins/coins.js";
import wheelsLook, { kinds as onWheels } from "./components/usage-odometer/usage-odometer.js";
import { next } from "./components/usage-odometer/wheels.js";

const usage = (props) => [{ id: "usage", kind: "usage", props }];
const told = (make, props) => make()(usage(props), 0).drawn.map((one) => one.props);
const both = [wheelsLook, coinsLook];

/** Enough of a page to draw in. */
function page(t) {
  const el = (tag) => ({
    tag, className: "", dataset: {}, children: [], attributes: new Set(), words: "",
    style: { setProperty(name, value) { this[name] = value; } },
    get firstChild() { return this.children[0]; },
    get firstElementChild() { const [one] = this.children; return one && { remove: () => this.children.shift() }; },
    get textContent() { return this.words + this.children.map((one) => one.textContent).join(""); },
    set textContent(words) { this.children = []; this.words = words; },
    append(...more) { this.children.push(...more); },
    prepend(...more) { this.children.unshift(...more); },
    replaceChildren(...more) { this.words = ""; this.children = more; },
    toggleAttribute(name, on) { if (on) this.attributes.add(name); else this.attributes.delete(name); },
  });
  globalThis.document = { createElement: el };
  t.after(() => { delete globalThis.document; });
  return el("div");
}

test("the amount is shown in the words of the hub, with the tokens beside it", () => {
  for (const make of both) {
    const [{ large, small }] = told(make, { usd: 0.421, cost: "~$0.42", tokens: "31k tokens" });
    assert.deepEqual([large, small], ["~$0.42", "31k tokens"]);
  }
});

test("what cost nothing shows its tokens and no amount, and nothing used shows nothing", () => {
  for (const make of both) {
    const [{ large, small }] = told(make, { usd: 0, cost: "", tokens: "12.4k tokens" });
    assert.deepEqual([large, small], ["12.4k", "tokens"]);
    for (const none of [{}, { cost: "", tokens: "" }, { usd: 0, cost: "", tokens: "0 tokens" }]) assert.deepEqual(told(make, none), []);
    assert.equal(make()(usage({ cost: "~$1.00" }), 0).until, Infinity);
  }
  assert.deepEqual(told(coinsLook, { cost: "", tokens: "12.4k" })[0].stacks, [0, 0, 0, 0, 0]);
});

test("the coins are the digits of the amount, and never more than have room", () => {
  assert.deepEqual(stacks("~$0.42"), [0, 0, 0, 4, 2]);
  assert.deepEqual(stacks("~$12.47"), [0, 1, 2, 4, 7]);
  assert.deepEqual(stacks("<$0.01"), [0, 0, 0, 0, 1]);
  assert.deepEqual(stacks("~$1234.56"), [1, 2, 3, 4, 5]);
  for (const cost of ["", "much", "~$99999.99"]) {
    const all = stacks(cost);
    assert.ok(all.length === STACKS && all.every((count) => count >= 0 && count <= MOST), `${cost} ${all}`);
  }
});

test("a wheel only goes on, and by less than one round", () => {
  assert.equal(next(9, 0), 10);
  assert.equal(next(10, 0), 10);
  assert.equal(next(12, 1), 21);
});

test("a digit keeps its wheel when the amount gets longer, and the first one is there without a turn", (t) => {
  const el = page(t), draw = (large) => onWheels.wheels.default(el, { large, small: "31k" });
  draw("~$9.98");
  const row = () => el.children[0].children, cents = row().at(-1);
  assert.equal(cents.dataset.turned, "8");
  draw("~$10.01");
  assert.equal(row().length, 7);
  assert.equal(row().at(-1), cents);
  assert.equal(cents.dataset.turned, "11");
  assert.deepEqual(row().map((one) => one.className), ["still", "still", "wheel", "wheel", "still", "wheel", "wheel"]);
  draw("5k");
  assert.deepEqual(row().map((one) => one.className), ["wheel", "still"]);
  assert.equal(el.children[1].textContent, "31k");
});

test("ten coins become one of the next kind, and stacks that are not needed take no room", (t) => {
  const el = page(t), draw = (cost) => onTable.coins.default(el, { large: cost, small: "", stacks: stacks(cost) });
  const on = () => el.children[0].children.map((stack) => (stack.attributes.has("data-none") ? null : stack.children.filter((coin) => coin.attributes.has("data-on")).length));
  draw("~$0.09");
  assert.deepEqual(on(), [null, null, null, null, 9]);
  draw("~$0.10");
  assert.deepEqual(on(), [null, null, null, 1, 0]);
  draw("");
  assert.deepEqual(on(), [null, null, null, null, null]);
});
