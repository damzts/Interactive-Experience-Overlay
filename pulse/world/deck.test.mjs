import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { deck, HIGH, kinds, LIES_MS } from "./kinds/deck/look.js";

const fact = (kind, props, id = kind, more = {}) => ({ id, kind, props, live: true, ...more });
const answers = (...counts) => counts.map((count, i) => ({ call: `!${i + 1}`, text: `Answer ${i}`, count, won: false }));
const vote = (more) => fact("vote", { question: "Weather?", text: "Type", note: "", state: "open", answers: answers(4, 1, 0), ...more });
const job = (id, state, more) => fact("job", { who: id, what: "Fix it", note: "", state, used: 0.4, ...more }, id);
const says = (more) => fact("caption", { by: "persona", text: "Hello", tone: "reply", who: { id: "ene", name: "Ene" }, ...more });
const see = (role, ...facts) => deck(role)()(facts, 0).drawn;
const held = (drawn) => drawn.filter(({ kind }) => kind === "held");

test("of several jobs what ended is the large card, last and on top", () => {
  const hand = held(see("job", job("a", "done"), job("b", "working")));
  assert.deepEqual(hand.map(({ id, props }) => [id, props.of, props.large]), [["job-b", "job", false], ["job-a", "ended", true]]);
});

test("with nothing on nothing is seen, and nobody else's words are a card", () => {
  for (const drawn of [see("vote"), see("says", fact("caption", { by: "host", text: "Hi", past: false })), see("raid", fact("raid", { viewers: 0 }))]) {
    assert.deepEqual(drawn.map(({ kind }) => kind), ["table"]);
  }
});

test("a vote has its answers beside it, as high as they have votes, and then only the one that won", () => {
  const cards = (drawn) => drawn.filter(({ kind }) => kind === "answer").map(({ props }) => [props.call, props.high, props.won]);
  assert.deepEqual(cards(see("vote", vote())), [["!1", 1, false], ["!2", 0.25, false], ["!3", 0, false]]);
  const won = answers(4, 1);
  won[0].won = true;
  assert.deepEqual(cards(see("vote", vote({ state: "done", answers: won }))), [["!1", 1, true]]);
});

test("however much there is, no card is beyond its box, which is as wide in the stylesheet, and each shows an edge", () => {
  const line = (id) => fact("message", { name: id, text: "hi", color: "#f00" }, id), many = (make) => Array.from({ length: 9 }, (_, i) => make(`j${i}`));
  const all = { job: many((id) => job(id, "working")), chat: many(line), vote: [vote({ answers: answers(...Array(9).fill(1)) })], says: [says()], raid: [fact("raid", { viewers: 9 })],
    work: [fact("work", { work: "reply", title: "x" })], question: [fact("question", { title: "V" })], hint: [fact("notice", { title: "x" })], now: [fact("now", { text: "x" })] };
  for (const [role, facts] of Object.entries(all)) {
    const css = readFileSync(new URL(`./components/deck-${role}/deck-${role}.css`, import.meta.url), "utf8"), across = Number(css.match(/--across: (\d+);/)[1]);
    const placed = see(role, ...facts).filter(({ kind }) => kind === "held" || kind === "answer");
    assert.ok(placed.length, role);
    placed.forEach(({ props: { x, wide } }, i) => {
      assert.ok(x >= 0 && x + wide <= across, `${role}: ${x} ${wide}`);
      if (i) assert.ok(x - placed[i - 1].props.x > 2);
    });
  }
});

test("each new message lies on the pile for its time, and what was there when the page loaded does not", () => {
  const look = deck("crowd")(), at = (messages, now) => {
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

test("the pile knows that Claude works also when viewers may not know at what", () => {
  const pile = (...facts) => see("crowd", ...facts).find(({ kind }) => kind === "pile")?.props;
  const secret = fact("work", { work: "reply", title: "", text: "", note: "" });
  assert.deepEqual([pile(secret).works, held(see("work", secret)).length, pile(fact("crowd", { messages: 1 })).works, pile()], [true, 0, false, undefined]);
});

test("a card for each call to Claude lies on the pile, with the sum on top", () => {
  const pile = (count) => see("cost", fact("usage", { cost: "~$0.42", tokens: "31k tokens", calls: `${count} calls`, count })).map(({ kind, props }) => [kind, props.cards, props.title, props.text]);
  assert.deepEqual(pile(1), [["pile", 0, "~$0.42", "1 calls"]]);
  assert.deepEqual([pile(5)[0][1], pile(900)[0][1], pile(undefined)[0][1]], [4, HIGH, 0]);
  assert.deepEqual(see("cost"), [], "nothing was called");
});

test("a fact that says nonsense stops nothing", (t) => {
  t.mock.method(console, "error", () => {});
  assert.deepEqual(held(see("vote", fact("vote", { state: "open" }))), []);
  assert.equal(see("crowd", fact("crowd", { messages: "many" })).length, 1);
  assert.equal(held(see("hint", fact("notice", { title: 3 }))).length + held(see("says", says({ who: null }))).length, 2);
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

const cast = fact("cast", { personas: ["ene", "kaz", "ana"].map((id) => ({ id, name: id, src: `/media/${id}.webp` })) });
const speaker = (id, talking, src = `/media/${id}-2.webp`) => fact("speaker", { talking, src, who: { id, name: id } }, `speaker-${id}`);
const people = (...facts) => see("cast", ...facts).filter(({ kind }) => kind === "person").map(({ props }) => props);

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
