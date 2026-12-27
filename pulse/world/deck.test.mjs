import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import make, { kinds } from "./components/deck/deck.js";
import makeCast from "./components/deck-cast/deck-cast.js";
import { HIGH, LIES_MS } from "./sets/deck/hand.js";

const fact = (kind, props, id = kind, more = {}) => ({ id, kind, props, live: true, ...more });
const answers = (...counts) => counts.map((count, i) => ({ call: `!${i + 1}`, text: `Answer ${i}`, count, won: false }));
const vote = (more) => fact("vote", { question: "Weather?", text: "Type", note: "", state: "open", answers: answers(4, 1, 0), ...more });
const job = (id, state, more) => fact("job", { who: id, what: "Fix it", note: "", state, used: 0.4, ...more }, id);
const says = (more) => fact("caption", { by: "persona", text: "Hello", tone: "reply", who: { id: "ene", name: "Ene" }, ...more });
const see = (...facts) => make()(facts, 0).drawn;
const held = (drawn) => drawn.filter(({ kind }) => kind === "held");
const all = [fact("raid", { viewers: 42 }), vote(), job("a", "working"), job("b", "done"), fact("work", { work: "reply", title: "Thinks", text: "x", note: "" }),
  fact("question", { title: "V", text: "Why?" }), fact("notice", { title: "You can", text: "x", soon: false }), says()];

test("each fact is a card, and what matters most is the large one, last and on top", () => {
  const hand = held(see(...all));
  assert.deepEqual(hand.map(({ props }) => props.of), ["notice", "work", "job", "ended", "raid", "vote", "question", "says"]);
  assert.deepEqual(hand.filter(({ props }) => props.large).map(({ id }) => id), ["who-ene"]);
  assert.equal(new Set(see(...all).map(({ id }) => id)).size, see(...all).length);
});

test("with nothing on nothing is seen, and nobody else's words are a card", () => {
  for (const drawn of [see(), see(fact("caption", { by: "host", text: "Hi", past: false }), fact("message", { text: "hi" }), fact("raid", { viewers: 0 }))]) {
    assert.deepEqual(drawn.map(({ kind }) => kind), ["table"]);
  }
});

test("a vote has its answers beside it, as high as they have votes, and then only the one that won", () => {
  const cards = (drawn) => drawn.filter(({ kind }) => kind === "answer").map(({ props }) => [props.call, props.high, props.won]);
  assert.deepEqual(cards(see(vote())), [["!1", 1, false], ["!2", 0.25, false], ["!3", 0, false]]);
  const won = answers(4, 1);
  won[0].won = true;
  assert.deepEqual(cards(see(vote({ state: "done", answers: won }))), [["!1", 1, true]]);
  assert.deepEqual(cards(see(vote(), says())), [], "behind another card it has them on its edge");
  assert.equal(held(see(vote(), says()))[0].props.rows.length, 3);
});

test("however much there is, no card is beyond the hand, and each shows an edge", () => {
  const jobs = Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working"));
  for (const facts of [[...all, ...jobs], [vote({ answers: answers(...Array(9).fill(1)) }), ...jobs, all[4], all[6]], [vote()]]) {
    const placed = see(...facts).filter(({ kind }) => kind === "held" || kind === "answer");
    placed.forEach(({ props: { x, wide } }, i) => {
      assert.ok(x >= 18 && x + wide <= 126.001, `${x} ${wide}`);
      if (i) assert.ok(x - placed[i - 1].props.x > 2);
    });
  }
});

test("the card of what a persona says has its own picture, and only one that the hub serves", () => {
  const speaker = (id, src) => fact("speaker", { mood: "happy", talking: true, src, who: { id } }, `speaker-${id}`);
  const src = (...facts) => held(see(says(), ...facts)).at(-1).props.src;
  assert.equal(src(speaker("ene", "/media/a.webp"), speaker("other", "/media/b.webp")), "/media/a.webp");
  for (const none of [[], [speaker("other", "/media/b.webp")], [speaker("ene", null)], [speaker("ene", "https://x.y/a.png")]]) assert.equal(src(...none), "");
  const alone = held(see(speaker("ene", "/media/a.webp")));
  assert.deepEqual(alone.map(({ id, props }) => [id, props.of, props.src]), [["who-ene", "thinks", "/media/a.webp"]], "while she thinks");
  assert.equal(held(see(speaker("ene", "/media/a.webp"), says())).length, 1, "and it stays the same card");
});

test("each new message lies on the pile for its time, and what was there when the page loaded does not", () => {
  const look = make(), at = (messages, now) => {
    const { drawn, until } = look([fact("crowd", { messages })], now);
    assert.ok(until > now, "the page would draw without end");
    return [drawn.find(({ kind }) => kind === "pile").props.cards, until];
  };
  assert.deepEqual(at(500, 0), [0, Infinity]);
  assert.deepEqual(at(501, 1000), [1, 1000 + LIES_MS]);
  assert.deepEqual(at(503, 2000), [3, 1000 + LIES_MS]);
  assert.deepEqual(at(503, 1000 + LIES_MS), [2, 2000 + LIES_MS]);
  assert.equal(at(1e9, 60_000)[0], HIGH);
  assert.deepEqual(at(1e9, 60_000 + LIES_MS), [0, Infinity]);
  assert.deepEqual(at(0, 200_000), [0, Infinity], "the hub began again");
});

test("the pile says what was used, and knows that Claude works also when viewers may not know at what", () => {
  const pile = (...facts) => see(...facts).find(({ kind }) => kind === "pile")?.props;
  assert.equal(pile(fact("usage", { cost: "$0.42", tokens: "31k" })).text, "$0.42");
  assert.equal(pile(fact("usage", { cost: "", tokens: "31k" })).text, "31k");
  const secret = fact("work", { work: "reply", title: "", text: "", note: "" });
  assert.deepEqual([pile(secret).works, held(see(secret)).length, pile(fact("crowd", { messages: 1 })).works, pile()], [true, 0, false, undefined]);
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  const drawn = see(fact("vote", { state: "open" }), fact("crowd", { messages: "many" }), fact("speaker", {}), fact("usage", {}), fact("notice", { title: 3 }), says({ who: null }));
  assert.deepEqual(held(drawn).map(({ props }) => props.of), ["notice", "says"]);
});

test("a touch goes through the hand, comes to rest, and then draws no frame", async (t) => {
  const frames = [], before = globalThis.requestAnimationFrame;
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => { globalThis.requestAnimationFrame = before; });
  const { place, wake } = await import("./kit.js");
  const waves = [0, 0, 0, 0, 0, 0], most = [...waves];
  const cards = waves.map((_, i) => ({ dataset: { place: String(i) }, style: { setProperty: (_, value) => { waves[i] = Number(value); most[i] = Math.max(most[i], Math.abs(waves[i])); } } }));
  let ms = performance.now();
  const run = () => { for (let i = 0; i < 3000; i++) { const f = frames.shift(); if (!f) return i; f((ms += 16)); } return Infinity; };
  kinds.table.default({ isConnected: true, dataset: {}, parentElement: { querySelectorAll: () => cards } }, { name: "hand" });
  assert.ok(run() <= 2, "nothing touched it");
  const hand = place("hand");
  for (let i = 0; i < 20; i++) hand.touch(hand.ends()[1] - 4, 40);
  wake();
  const took = run();
  assert.ok(took > 10 && took < 1000, `${took} frames`);
  assert.ok(most.every((far) => far > 0.05 && far <= 1), String(most));
  assert.ok(waves.every((far) => far === 0));
});

/** The parts of the set that show news, each with what its hand is wide. */
const PARTS = { vote: 90, job: 66, question: 34, hint: 34, raid: 66, says: 34, work: 44 };

test("each part of the set shows its own news alone, on the same card as the deck, and in its box", async () => {
  const jobs = Array.from({ length: 9 }, (_, i) => job(`j${i}`, "working"));
  for (const [name, across] of Object.entries(PARTS)) {
    const { default: part } = await import(`./components/deck-${name}/deck-${name}.js`), css = readFileSync(new URL(`./components/deck-${name}/deck-${name}.css`, import.meta.url), "utf8");
    assert.ok(css.includes(`--across: ${across};`), `${name} is as wide in its stylesheet`);
    const drawn = part()([...all, ...jobs, fact("crowd", { messages: 3 })], 0).drawn, cards = held(drawn);
    assert.ok(cards.length && cards.at(-1).props.large, name);
    assert.ok(cards.every(({ id }) => held(see(...all, ...jobs)).some((one) => one.id === id)), name);
    assert.equal(drawn.some(({ kind }) => kind === "pile"), false);
    for (const { props: { x, wide } } of drawn.filter(({ kind }) => kind === "held" || kind === "answer")) assert.ok(x >= 0 && x + wide <= across, `${name}: ${x} ${wide}`);
  }
});

const cast = fact("cast", { personas: ["ene", "kaz", "ana"].map((id) => ({ id, name: id, src: `/media/${id}.webp` })) });
const speaker = (id, talking, src = `/media/${id}-2.webp`) => fact("speaker", { talking, src, who: { id, name: id } }, `speaker-${id}`);
const people = (...facts) => makeCast()(facts, 0).drawn.filter(({ kind }) => kind === "person").map(({ props }) => props);

test("every persona has a card also while nobody is called, and several may think while one talks", () => {
  assert.deepEqual(people(cast).map(({ name, does, nth, of }) => [name, does, nth, of]), [["ene", "waits", 0, 3], ["kaz", "waits", 1, 3], ["ana", "waits", 2, 3]]);
  const called = people(cast, speaker("kaz", false), speaker("ana", true), speaker("ene", false, null));
  assert.deepEqual(called.map(({ does, src }) => [does, src]), [["thinks", "/media/ene.webp"], ["thinks", "/media/kaz-2.webp"], ["talks", "/media/ana-2.webp"]]);
  assert.deepEqual(called.map(({ place }) => place), [3, 2, 1], "a voice moves the card of whoever talks the most");
});

test("a picture that the hub does not serve is not on a card, and whoever talks has a card in any case", () => {
  assert.equal(people(fact("cast", { personas: [{ id: "ene", name: "Ene", src: "https://x.y/a.png" }] }))[0].src, "");
  assert.deepEqual(people(speaker("ene", true)).map(({ name, does }) => [name, does]), [["ene", "talks"]]);
  assert.deepEqual(people(fact("cast", { personas: "many" })), []);
});
