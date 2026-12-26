// @ts-check
// Water along the bottom edge for all that the wires tell. Each message falls in as a drop, a raid is a swell, and news floats. What
// has a share, such as an answer or a job, stands out of the water by as much.
import { fewer, from, layered, news, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as float from "./float.js";
import * as depth from "./depth.js";
import * as water from "./water.js";

const back = { default: depth.back };
const glow = { default: depth.glow, LEAVE_MS: depth.LEAVE_MS };
const said = { default: depth.said, LEAVE_MS: depth.LEAVE_MS };
export const kinds = { back, float, glow, said, voice, water };

/** So many jobs have room. */
const MOST = 4;
/** What stays large if there is no room for all. The least comes first. */
const FIRST = { question: 0, vote: 1, raid: 2, ended: 3, soon: 4, job: 5, notice: 6 };
/** From the left to the right, and it never changes, so nothing passes another. */
const FLOATS = { vote: 1, question: 20, raid: 21, job: 22, notice: 23 };
/** Below the floats are the back of the water and the light in it. Before them are its front, and the words that are in it. */
const BACK = -2, GLOW = -1, FRONT = 50, WORDS = 51;

/** @param {keyof typeof FLOATS} where @param {keyof typeof FIRST} first @param {Record<string, any>} props */
const floats = (where, first, props) => ({ kind: "float", z: FLOATS[where], props: { ...props, first: FIRST[first] } });

const look = from({
  raid: ({ viewers }) => (viewers ? [floats("raid", "raid", { title: `+${viewers}`, tone: "done", large: true })] : []),
  vote(vote) {
    const all = vote.answers.reduce((/** @type {number} */ sum, /** @type {any} */ { count }) => sum + count, 0) || 1;
    return [floats("vote", "vote", news.vote(vote)), ...standing(vote).map(({ call, text, count, at }) => (
      { ...floats("vote", "vote", { call, text, count, tone: vote.state, share: count / all }), id: `vote-${at}`, z: FLOATS.vote + at }))];
  },
  job(job, id) {
    const ended = job.state === "done" || job.state === "failed";
    // It is up when it is done, and the water carries it.
    return [{ ...floats("job", ended ? "ended" : "job", { ...news.job(job), share: ended ? 0 : job.used ?? 0, brief: !ended }), id: `job-${id}` }];
  },
  work: (work, id) => [
    { kind: "glow", z: GLOW, id: `glow-${id}`, props: {} },
    ...(work.title ? [{ kind: "said", z: WORDS, id: `work-${id}`, props: { title: work.title, text: work.text } }] : []),
  ],
  usage: ({ cost, tokens }) => (cost || tokens ? [{ kind: "said", z: WORDS, props: { text: cost || tokens, right: true } }] : []),
  question: ({ title, text, note }) => [floats("question", "question", { title, text, note, tone: "asks", wide: true })],
  notice: (notice) => [floats("notice", notice.soon ? "soon" : "notice", news.notice(notice))],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", props: { on: "tide", text } }] : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(fewer(facts, MOST), now);
  const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
  const raid = last("raid");
  // Of a raid that was here before the page, only the number is told.
  const swell = raid?.live ? { of: `${raid.id} ${raid.props.viewers}`, viewers: Number(raid.props.viewers) || 0 } : undefined;
  const front = { messages: Number(last("crowd")?.props.messages ?? NaN), swell };
  return { drawn: layered([{ id: "back", kind: "back", z: BACK, props: {} }, { id: "water", kind: "water", z: FRONT, props: front }, ...drawn]), until };
};
