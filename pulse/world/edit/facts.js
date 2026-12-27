// @ts-check
// What is made up for the editor, so that nothing is empty while it is arranged. The names are those of the demo. Kinds that only the
// owner knows stay empty.

/** @typedef {{ id: string, kind: string, props: Record<string, any>, ttl_ms?: number }} Put */
/** `each` comes every so many seconds. @typedef {{ facts: Put[], each?: (round: number) => Put[], seconds: number }} Moment */

const LINES = [["Mossy-Rock", "#9acd32", "what a view from up there"], ["Sir-Waffle", "#daa520", "this music is so good"],
  ["Tiny-Cloud", "#7fd8ff", "what should we build first?"], ["Space-Noodle", "#ff69b4", "get comfy, there is room for everybody who comes by"],
  ["Turbo-Snail", "#00e07a", "team bridge!"], ["Lost-Pixel", "#b39ddb", "a bridge with a waffle stand, please"]];

/** @param {number} n @returns {Put} */
const line = (n) => {
  const [name, color, text] = LINES[n % LINES.length];
  return { id: `message-${n}`, kind: "message", props: { name, color, text, about: `m${n}` }, ttl_ms: 12_000 };
};
/** @param {number} messages @returns {Put} */
const crowd = (messages) => ({ id: "crowd", kind: "crowd", props: { messages } });
/** @param {number} n @returns {Put} */
const vote = (n) => ({ id: "vote", kind: "vote", props: { question: "What should the weather be?", text: "Type !1, !2 or !3", note: "14 s left", seconds_left: 14, state: "open",
  answers: ["rain", "wind", "static"].map((text, i) => ({ call: `!${i + 1}`, text, count: [4 + n, 2 + Math.floor(n / 2), 1][i], won: false })) } });
/** @param {string} id @param {string} who @param {string} what @param {string} note @param {number} used @returns {Put} */
const job = (id, who, what, note, used) => ({ id, kind: "job", props: { who, what, note, used, state: "working", read_seconds: null } });
/** After so many more calls. @param {number} n @returns {Put} */
const spent = (n) => ({ id: "usage", kind: "usage", props: { usd: 0.42 + n / 100, cost: `~$${(0.42 + n / 100).toFixed(2)}`, tokens: `${31 + n}k tokens`, title: "Claude so far",
  count: 12 + n, calls: `${12 + n} calls · ${31 + n}k tokens`, last: "the last one ~$0.01", text: `${12 + n} calls · ${31 + n}k tokens · about $${(0.42 + n / 100).toFixed(2)}` } });
/** Always with another id, because it is over after a while. @param {number} n @returns {Put} */
const raid = (n) => ({ id: `raid-${n}`, kind: "raid", props: { viewers: 42 }, ttl_ms: 9000 });

/** @param {{ id: string, name: string, src: string | null }[]} cast @returns {Record<string, Moment>} */
export function moments(cast) {
  const first = cast[0] ?? { id: "somebody", name: "Somebody", src: null }, who = { id: first.id, name: first.name, cast: cast.map(({ id }) => id) };
  const chat = [...LINES.keys()].map(line), begin = LINES.length;
  const more = (/** @type {number} */ n) => [line(begin + n), crowd(begin + n)];
  const jobs = [job("job-1", "coder", "make the start button easier to find", "running the tests", 0.42), job("job-2", "reviewer", "look for typos in the menus", "opening files", 0.15)];
  /** @type {Put[]} */
  const talk = [
    { id: "speaker", kind: "speaker", props: { mood: "happy", talking: true, who, src: first.src } },
    { id: "caption", kind: "caption", props: { by: "persona", tone: "reply", who, text: "A bridge! Then everybody can come and visit, and we never get wet feet." } },
  ];
  /** @type {Put[]} */
  const rest = [
    { id: "cast", kind: "cast", props: { personas: cast.length ? cast : [first] } },
    { id: "work", kind: "work", props: { work: "reply", title: "Thinking", text: "Weighing a house against a bridge", note: "" } },
    spent(0),
    { id: "question", kind: "question", props: { title: "Tiny-Cloud", text: `${first.name}, what should we build first, a house up on the hill or a bridge over the river?`, note: "Weighing a house against a bridge" } },
    { id: "hint", kind: "notice", props: { title: "You can", text: `call ${first.name} by name, and get an answer`, soon: false } },
    { id: "now", kind: "now", props: { text: "Waffle Quest", since: Date.now() - 1_500_000 } },
    { id: "evening", kind: "evening", props: { subs: 14, follows: 60, raids: 2, jobs: 5, votes: 4 } },
    { id: "flow", kind: "flow", props: { nodes: ["chat", "twitch", "crowd", "vote", "presenter", "mouth"].map((who, i) => ({ who, count: i * 3 })) } },
    { id: "chat", kind: "chat", props: { viewers: 12 } },
  ];
  const votes = (/** @type {number} */ n) => vote(n % 12);
  return {
    everything: { facts: [...chat, crowd(begin), votes(0), ...jobs, ...rest, ...talk, raid(0)], seconds: 1,
      each: (n) => [...more(n), votes(n), spent(Math.ceil(n / 4)), ...(n % 12 ? [] : [raid(n)])] },
    chat: { facts: [...chat, crowd(begin)], each: more, seconds: 1 },
    vote: { facts: [votes(0)], each: (n) => [votes(n)], seconds: 1 },
    raid: { facts: [raid(0)], each: (n) => [raid(n)], seconds: 11 },
    jobs: { facts: jobs, seconds: 1 },
    talk: { facts: [...talk, rest[0]], seconds: 1 },
    nothing: { facts: [], seconds: 1 },
  };
}
