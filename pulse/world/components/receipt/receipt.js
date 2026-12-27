// @ts-check
// A strip of paper. Each thing is printed on a slip of its own at the top, and pushes the older ones down. What is over is torn off.
// The end of the paper always hangs out: it has a bar for each message, and what was used.
import { fewer, from, news, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as code from "./code.js";
import * as printer from "./printer.js";
import * as slip from "./slip.js";
import * as total from "./total.js";
import * as wave from "./wave.js";

export const kinds = { code, printer, slip, total, voice, wave };
export const parts = ["head", "news", "end"];

/** So many jobs have room. Of more than three slips, two have all their words, and the others are short. */
const MOST = 4, WHOLE = 2;

/** How far up a slip is, and else the newer one. What does not fit is at the bottom. What ended is above all but the voice, and what waits
 * for viewers follows. */
const FIRST = { work: 0, notice: 0, job: 1, raid: 1, question: 2, vote: 2, ended: 3, voice: 4 };
/** What ended is a slip of its own, so that it is printed anew at the top.
 * @param {"work" | "notice" | "job" | "raid" | "question" | "vote"} of @param {Record<string, any>} props @param {string} id @param {boolean} [ended] */
const prints = (of, props, id, ended = false) => (
  { kind: "slip", part: "news", id: `${of}-${id}${ended ? "-end" : ""}`, z: FIRST[ended ? "ended" : of], props: { of, ...props } });

const look = from({
  crowd: ({ messages }) => [{ kind: "code", part: "end", props: { messages: Number(messages) || 0 } }],
  usage: ({ title, cost, tokens }) => [{ kind: "total", part: "end", z: 1, props: { title, cost, tokens } }],
  raid: ({ viewers }, id) => (viewers ? [prints("raid", { title: `+${viewers}`, tone: "done" }, id)] : []),
  vote: (vote, id) => [prints("vote", { ...news.vote(vote), rows: standing(vote) }, id, vote.state !== "open")],
  job: (job, id) => [prints("job", news.job(job), id, job.state === "done" || job.state === "failed")],
  work: (work, id) => [prints("work", news.work(work), id)],
  question: ({ title, text, note }, id) => [prints("question", { title, text, note, tone: "asks" }, id)],
  notice: (notice, id) => [prints("notice", news.notice(notice), id)],
  caption: ({ by, text }) => (by !== "persona" ? [] : [
    { kind: "voice", part: "head", props: { on: "receipt", text } }, { kind: "wave", id: "wave", part: "news", z: FIRST.voice, props: {} }]),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(fewer(facts, MOST), now);
  // From the top to the bottom.
  drawn.reverse();
  const slips = drawn.filter(({ kind }) => kind === "slip");
  slips.forEach((one, i) => { one.props = { ...one.props, small: slips.length > WHOLE + 1 && i >= WHOLE }; });
  const busy = slips.some(({ props }) => props.of === "work");
  return { drawn: [{ id: "printer", kind: "printer", part: "head", z: 0, props: { busy } }, ...drawn], until };
};
