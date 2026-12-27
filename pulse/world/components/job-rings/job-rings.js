// @ts-check
// A session or a task as a round gauge, with who does it and what beside it.
import { fewer, from, news } from "../../facts.js";
import * as gauge from "./gauge.js";

export const kinds = { gauge };

/** So many have room. */
const MOST = 5;

const look = from({
  job(job, id) {
    const used = typeof job.used === "number" && Number.isFinite(job.used) ? Math.min(1, Math.max(0, job.used)) : null;
    const { title, text, note, tone, scroll_seconds } = news.job(job), ended = tone === "done" || tone === "failed";
    // How many others there are is only a number in a ring.
    if (id === "more") return [{ kind: "gauge", props: { inside: title, tone, part: 0, turns: false, words: null } }];
    return [{ kind: "gauge", props: {
      inside: tone === "done" ? "✓" : tone === "failed" ? "✕" : used === null ? "" : `${Math.round(100 * used)}%`,
      tone, part: tone === "done" ? 1 : used ?? (ended ? 1 : 0.25), turns: !ended && used === null,
      words: { title, text, note: ended ? "" : note, scroll_seconds: ended ? scroll_seconds : undefined },
    } }];
  },
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(fewer(facts, MOST), now);
  for (const one of drawn) one.props.jobs = Math.min(4, drawn.length);
  return { drawn, until };
};
