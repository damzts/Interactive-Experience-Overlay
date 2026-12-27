// @ts-check
// Water along the bottom edge of the box. Each message falls in as a drop, a raid is a swell, and news floats. What has a share,
// such as an answer or a job, stands out of the water by as much.
import { fewer, from, layered, news, standing } from "../../facts.js";
import { only } from "../news.js";
import * as voice from "../voice.js";
import * as float from "./float.js";
import * as depth from "./depth.js";
import * as water from "./water.js";

const back = { default: depth.back, LEAVE_MS: depth.LEAVE_MS };
const glow = { default: depth.glow, LEAVE_MS: depth.LEAVE_MS };
const said = { default: depth.said, LEAVE_MS: depth.LEAVE_MS };
export const kinds = { back, float, glow, said, voice, water };

/** So many jobs have room. */
const MOST = 4;
/** What stays large if there is no room for all: what ended before what goes on. */
const FIRST = { ended: 0, job: 1 };
/** Below the floats are the back of the water and the light in it. Before them are its front, and the words that are in it. */
const BACK = -2, GLOW = -1, FRONT = 50, WORDS = 51;

/** From the left to the right by `z`, which never changes, so nothing passes another. @param {Record<string, any>} props @param {number} [z] @param {number} [first] */
const floats = (props, z = 0, first = 0) => ({ kind: "float", z, props: { ...props, first } });
/** How far out of the water a persona stands. @type {Record<string, number>} */
const RISES = { waits: 0, thinks: 0.35, talks: 0.7 };

/** @param {string} name What a voice calls the water. */
const table = (name) => from({
  raid: ({ viewers }) => (viewers ? [floats({ title: `+${viewers}`, tone: "done", large: true })] : []),
  vote(vote) {
    const all = vote.answers.reduce((/** @type {number} */ sum, /** @type {any} */ { count }) => sum + count, 0) || 1;
    return [floats(news.vote(vote)), ...standing(vote).map(({ call, text, count, at }) => (
      { ...floats({ call, text, count, tone: vote.state, share: count / all }), id: `vote-${at}`, z: at }))];
  },
  job(job, id) {
    const ended = job.state === "done" || job.state === "failed";
    // It is up when it is done, and the water carries it.
    return [{ ...floats({ ...news.job(job), share: ended ? 0 : job.used ?? 0, brief: !ended }, 0, ended ? FIRST.ended : FIRST.job), id: `job-${id}` }];
  },
  work: (work, id) => [
    { kind: "glow", z: GLOW, id: `glow-${id}`, props: {} },
    ...(work.title ? [floats({ ...news.work(work), wide: true })] : []),
  ],
  usage: ({ cost, tokens }) => (cost || tokens ? [{ kind: "said", z: WORDS, props: { text: cost || tokens, right: true } }] : []),
  question: ({ title, text, note }) => [floats({ title, text, note, tone: "asks", wide: true })],
  notice: (notice) => [floats({ ...news.notice(notice), wide: true })],
  card: (card) => [card.of === "person" ? floats({ ...card, tone: card.does, share: RISES[card.does] }, card.nth)
    : floats({ ...card, wide: card.of !== "line" })],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", props: { on: name, text } }] : []),
})();

/** @param {import("../news.js").Role} role */
export const tide = (role) => only(role, () => {
  const name = `tide-${role}`, look = table(name);
  return (facts, now) => {
    const told = look(fewer(facts, MOST), now), until = told.until;
    const drawn = told.drawn.filter(({ kind }) => role !== "crowd" || kind !== "float");
    // Only for chat there is always water.
    if (role !== "crowd" && !drawn.some(({ kind }) => kind === "float" || kind === "voice")) return { drawn: [], until };
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
    const raid = last("raid");
    // Of a raid that was here before the page, only the number is told.
    const swell = raid?.live ? { of: `${raid.id} ${raid.props.viewers}`, viewers: Number(raid.props.viewers) || 0 } : undefined;
    const front = { name, messages: Number(last("crowd")?.props.messages ?? NaN), swell };
    return { drawn: layered([{ id: "back", kind: "back", z: BACK, props: {} }, { id: "water", kind: "water", z: FRONT, props: front }, ...drawn]), until };
  };
});
