// @ts-check
// A strip of paper. Each thing is printed on a slip of its own at the top, and pushes the older ones down. What is over is torn off.
// The one of chat has a bar for each message, and what was used.
import { fewer, from, news, standing } from "../../facts.js";
import { only } from "../news.js";
import * as person from "../person.js";
import * as voice from "../voice.js";
import * as code from "./code.js";
import * as printer from "./printer.js";
import * as slip from "./slip.js";
import * as total from "./total.js";
import * as wave from "./wave.js";

export const kinds = { code, person, printer, slip, total, voice, wave };
export const parts = ["head", "news", "end"];

/** So many jobs have room. Of more than three slips, two have all their words, and the others are short. */
const MOST = 4, WHOLE = 2;

/** How far up a slip is, and else the newer one. What does not fit is at the bottom. */
const FIRST = { ended: 1, voice: 2 };
/** What ended is a slip of its own, so that it is printed anew at the top. @param {string} of @param {Record<string, any>} props @param {string} id @param {boolean} [ended] */
const prints = (of, props, id, ended = false) => (
  { kind: "slip", part: "news", id: `${of}-${id}${ended ? "-end" : ""}`, z: ended ? FIRST.ended : 0, props: { of, ...props } });

/** @param {string} name What a voice calls the paper. */
const table = (name) => from({
  crowd: ({ messages }) => [{ kind: "code", part: "end", props: { messages: Number(messages) || 0 } }],
  usage: ({ title, cost, tokens }) => [{ kind: "total", part: "end", z: 1, props: { title, cost, tokens } }],
  raid: ({ viewers }, id) => (viewers ? [prints("raid", { title: `+${viewers}`, tone: "done" }, id)] : []),
  vote: (vote, id) => [prints("vote", { ...news.vote(vote), rows: standing(vote) }, id, vote.state !== "open")],
  job: (job, id) => [prints("job", news.job(job), id, job.state === "done" || job.state === "failed")],
  work: (work, id) => [prints("work", news.work(work), id)],
  question: ({ title, text, note }, id) => [prints("question", { title, text, note, tone: "asks" }, id)],
  notice: (notice, id) => [prints("notice", news.notice(notice), id)],
  card: (card, id) => [card.of === "person" ? { kind: "person", part: "news", z: -card.nth, props: card } : prints(card.of, card, id)],
  caption: ({ by, text }) => (by !== "persona" ? [] : [
    { kind: "voice", part: "head", props: { on: name, text } }, { kind: "wave", id: "wave", part: "news", z: FIRST.voice, props: { name } }]),
})();

/** @param {import("../news.js").Role} role */
export const receipt = (role) => only(role, () => {
  const look = table(`receipt-${role}`);
  return (facts, now) => {
    const { drawn, until } = look(fewer(facts, MOST), now);
    // From the top to the bottom.
    drawn.reverse();
    const seen = role === "crowd" ? drawn.filter(({ part }) => part === "end") : drawn.filter(({ kind }) => role !== "cast" || kind !== "wave");
    const slips = seen.filter(({ kind }) => kind === "slip");
    slips.forEach((one, i) => { one.props = { ...one.props, small: slips.length > WHOLE + 1 && i >= WHOLE && role === "job" }; });
    const busy = facts.some(({ kind }) => kind === "work");
    return { drawn: seen.length || busy ? [{ id: "printer", kind: "printer", part: "head", z: 0, props: { busy } }, ...seen] : [], until };
  };
});
