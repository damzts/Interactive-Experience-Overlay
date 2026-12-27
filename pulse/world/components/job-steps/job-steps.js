// @ts-check
// A session or a task as a line of steps. The hub only tells the step that a job is on, so the ones before are remembered here.
import { fewer, from, news } from "../../facts.js";
import * as steps from "./steps.js";

export const kinds = { steps };

/** So many jobs have room. */
const MOST = 5;
/** So many steps of each have room, if there are one, two, three or more jobs. */
const ROOM = [6, 3, 2, 1];

/** @typedef {{ key: string, text: string }} Step */
const look = from({ job: (job, id) => [{ kind: "steps", props: { ...news.job(job), ended: job.state === "done" || job.state === "failed", more: id === "more" } }] })();

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** What each job was asked and has done, and whether it was over. @type {Map<string, { asked: string, did: Step[], count: number, over: boolean }>} */
  let known = new Map();
  return (facts, now) => {
    // Also of those that have no room now.
    const all = look(facts, now).drawn;
    known = new Map(all.map(({ id, props }) => {
      let mine = known.get(id);
      // One that is taken up again begins a new line.
      if (!mine || (mine.over && !props.ended)) mine = { asked: "", did: [], count: mine?.count ?? 0, over: false };
      if (!props.ended) mine.asked = String(props.text ?? "").trim();
      const note = String(props.note ?? "").trim();
      if (note && note !== mine.did.at(-1)?.text) mine.did = [...mine.did, { key: `did-${++mine.count}`, text: note }].slice(-ROOM[0]);
      mine.over = props.ended;
      return [id, mine];
    }));

    const { drawn, until } = look(fewer(facts, MOST), now), room = ROOM[Math.min(drawn.length, ROOM.length) - 1];
    for (const one of drawn) {
      const { title, text, tone, used, scroll_seconds, ended, more } = one.props, mine = known.get(one.id);
      /** @type {Step[]} */
      const line = more || !mine ? [] : [...(mine.asked ? [{ key: "asked", text: mine.asked }] : []), ...mine.did, ...(ended ? [{ key: `end-${mine.count}`, text: String(text ?? "").trim() }] : [])];
      // The first says what it is about, so it stays while there is room.
      const seen = line.length <= room ? line : room > 1 ? [line[0], ...line.slice(1 - room)] : line.slice(-1);
      one.props = { title, tone, used: ended ? undefined : used, scroll_seconds: ended ? scroll_seconds : undefined, ended, jobs: Math.min(4, drawn.length), steps: seen };
    }
    return { drawn, until };
  };
};
