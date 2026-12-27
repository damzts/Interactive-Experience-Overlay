// @ts-check
// A panel. What matters most in it is large, and each other thing is one line below it. A voice and the messages of chat are seen on a
// strip, like something that touches water.
import { fewer, from, layered, news, standing } from "../../facts.js";
import { only } from "../news.js";
import * as person from "../person.js";
import * as voice from "../voice.js";
import * as beat from "./beat.js";
import * as item from "../item.js";
import * as lamp from "./lamp.js";
import * as spent from "./spent.js";
import * as surface from "./surface.js";

export const kinds = { beat, item, lamp, person, spent, surface, voice };
export const parts = ["strip", "news"];

/** So many jobs have room. */
const MOST = 5;
/** What is large if several jobs are there: one that has ended. */
const FIRST = { ended: 0, job: 1 };
/** @param {Record<string, any>} props @param {string} [id] */
const tells = (props, id) => ({ kind: "item", part: "news", props, ...(id && { id }) });

/** @param {string} name What a voice and a message call the strip. */
const table = (name) => from({
  crowd: ({ messages }) => [{ kind: "beat", part: "strip", props: { on: name, messages } }],
  raid: ({ viewers }) => (viewers ? [tells({ title: `+${viewers}`, tone: "done", large: true })] : []),
  vote: (vote) => [tells({ ...news.vote(vote), rows: standing(vote) })],
  job: (job, id) => [{ ...tells(news.job(job), `job-${id}`), z: job.state === "done" || job.state === "failed" ? FIRST.ended : FIRST.job }],
  work: (work, id) => [{ kind: "lamp", part: "strip", z: -2, id: `lamp-${id}` }, ...(work.title ? [tells(news.work(work))] : [])],
  usage: ({ cost, tokens }) => [{ kind: "spent", part: "strip", z: 1, props: { text: cost || tokens } }],
  question: ({ title, text, note }) => [tells({ title, text, note, tone: "asks" })],
  notice: (notice) => [tells(news.notice(notice))],
  card: (card) => [card.of === "person" ? { kind: "person", part: "news", props: card } : tells(card)],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "strip", props: { on: name, text } }] : []),
})();

/** @param {import("../news.js").Role} role */
export const panel = (role) => only(role, () => {
  const name = `panel-${role}`, look = table(name);
  return (facts, now) => {
    const { drawn, until } = look(fewer(facts, MOST), now), said = drawn.filter(({ part }) => part === "news");
    if (role === "job") said.forEach((one, i) => { one.props = { ...one.props, small: i > 0 }; });
    // With only the strip, what Claude thinks is not told.
    const seen = role === "crowd" ? drawn.filter(({ part }) => part === "strip") : drawn;
    const strip = role === "crowd" || role === "says" && said.length > 0;
    return { drawn: layered([...(strip ? [{ id: "surface", kind: "surface", part: "strip", z: 0, props: { name } }] : []), ...seen]), until };
  };
});
