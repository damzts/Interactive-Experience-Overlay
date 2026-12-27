// @ts-check
// A board of letters that flip. Its rows open when there is something to tell. What does not fit beside the most important takes turns.
import { fewer, from } from "../../facts.js";
import { only } from "../news.js";
import * as voice from "../voice.js";
import * as blocks from "./blocks.js";
import * as board from "./board.js";
import { large } from "./text.js";

export const kinds = { board, voice };

/** So many jobs have a row of their own. */
const MOST = 4;
const RAID_MS = 5000;
/** The least time for one page. */
const PAGE_MS = 6000;

/** @param {number} z @param {string} id @param {import("./blocks.js").Block} block */
const tells = (z, id, block) => [{ kind: "block", id, z, props: block }];
/** The least important has the lowest `z`. @param {string} name What a voice calls the board. */
const reader = (name) => from({
  notice: (notice, id) => tells(notice.soon ? 2 : 0, id, blocks.notice(notice)),
  job: (job, id) => tells(job.state === "done" || job.state === "failed" ? 3 : 1, id, blocks.job(job)),
  raid: (raid, id) => (raid.viewers ? tells(4, id, blocks.raid(raid)) : []),
  vote: (vote, id) => tells(5, id, blocks.vote(vote)),
  work: (work, id) => (work.title ? tells(1, id, blocks.work(work)) : []),
  // The first of the cast is at the top, and so is the first of what was said.
  card: (card, id) => tells(-(card.nth ?? 0), id, card.of === "person" ? blocks.person(card) : card.of === "line" ? blocks.line(card) : blocks.card(card)),
  question: (question, id) => tells(6, id, blocks.question(question)),
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", z: 9, props: { on: name, text } }] : []),
})();

/** The first stays, and the others share what it leaves. If one of them needs more than that, all take turns.
 * @template {{ props: { size: number } }} T @param {T[]} all @param {number} [high] @returns {T[][]} */
export function pages(all, high = board.ROWS) {
  const [first, ...others] = all;
  if (!first) return [];
  const stays = others.every(({ props }) => props.size <= high - first.props.size);
  /** @type {T[][]} */
  const made = stays && others.length ? [] : [[first]];
  const size = (/** @type {T[]} */ page) => page.reduce((sum, { props }) => sum + props.size, 0);
  for (const one of others) {
    const room = made.find((page) => size(page) + one.props.size <= high);
    if (room) room.push(one);
    else made.push(stays ? [first, one] : [one]);
  }
  return made;
}

/** The last lines of chat that have room, as one page. @template {{ props: { size: number } }} T @param {T[]} all @param {number} high @returns {T[][]} */
export function newest(all, high) {
  let room = high;
  const from = all.findLastIndex(({ props }) => (room -= props.size) < 0);
  return all.length ? [all.slice(from + 1)] : [];
}

/** How many rows the board of each has at most. */
const HIGH = { cast: 6, chat: 8, says: 5, vote: 8, job: 8, work: 4, question: 5, hint: 4, raid: 7, now: 3, crowd: 0 };

/** @param {import("../news.js").Role} role */
export const flaps = (role) => only(role, () => look(`flaps-${role}`, role));

/** @param {string} name @param {keyof typeof HIGH} role @returns {import("../../facts.js").Look} */
function look(name, role) {
  const high = HIGH[role], read = reader(name);
  /** Since when each text is up. One that was away begins again. @type {Map<string, number>} */
  let since = new Map();
  let order = "", page = 0, turned = 0;
  /** How many came with each raid that is there. @type {Map<string, unknown>} */
  let raids = new Map();
  let raid = { id: "", until: 0 };
  return (facts, now) => {
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind)?.props;
    for (const { id, kind, props, live } of facts) {
      if (kind === "raid" && live && props.viewers && raids.get(id) !== props.viewers) raid = { id, until: now + RAID_MS };
    }
    raids = new Map(facts.flatMap(({ id, kind, props }) => (kind === "raid" ? [[id, props.viewers]] : [])));

    let until = Infinity;
    /** @type {typeof since} */
    const kept = new Map();
    /** @param {string} of @returns {import("./blocks.js").Turn} */
    const turns = (of) => (name, count, ms) => {
      if (count < 2) return 0;
      const key = `${of}/${name}`, start = since.get(key) ?? now, at = Math.floor((now - start) / ms);
      kept.set(key, start);
      until = Math.min(until, start + (at + 1) * ms);
      return at % count;
    };

    const { drawn } = read(fewer(facts, MOST), now);
    const told = drawn.filter(({ kind }) => kind === "block").sort((a, b) => b.z - a.z), all = role === "chat" ? newest(/** @type {any[]} */ (told), high) : pages(/** @type {any[]} */ (told), high);
    /** @type {import("./text.js").Row[]} */
    let rows = [];
    if (now < raid.until && raids.has(raid.id)) {
      rows = large(`+${raids.get(raid.id)}`);
      until = raid.until;
      order = "";
    } else {
      const next = JSON.stringify(all.map((one) => one.map(({ id }) => id)));
      if (next !== order) [order, page, turned] = [next, 0, now];
      const stay = () => Math.max(PAGE_MS, ...all[page].map(({ props }) => props.need));
      if (all.length > 1 && now >= turned + stay()) [page, turned] = [(page + 1) % all.length, now];
      if (all.length > 1) until = turned + stay();
      const size = Math.max(0, ...all.map((one) => one.reduce((sum, { props }) => sum + props.size, 0)));
      rows = (all[page] ?? []).flatMap(({ id, props }) => props.rows(turns(id)));
      // The board is as high as its highest page, so that it does not open and shut with each.
      while (rows.length < size) rows.push({ words: [] });
    }
    const work = last("work"), usage = last("usage"), thinks = work && { text: work.text || work.title };
    const foot = role !== "crowd" ? undefined : blocks.foot(thinks, String(usage?.cost || usage?.tokens || ""), turns("foot"));
    since = kept;
    if (!rows.length && !foot) return { drawn: drawn.filter(({ kind }) => kind === "voice"), until };
    return {
      drawn: [{ id: "board", kind: "board", z: 0, props: { name, high, rows, foot, messages: Number(last("crowd")?.messages ?? NaN) } }, ...drawn.filter(({ kind }) => kind === "voice")],
      until,
    };
  };
}
