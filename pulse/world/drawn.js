// @ts-check
// A component that is only a table in world.toml: it draws the facts of one kind as one of the
// shapes below. The table has `{name}` where a value of the fact goes, so it fits the facts of any program.
import { from } from "./facts.js";
import * as bars from "./kinds/bars.js";
import * as card from "./kinds/card.js";
import * as count from "./kinds/count.js";
import * as dial from "./kinds/dial.js";
import * as image from "./kinds/image.js";
import * as lights from "./kinds/lights.js";
import * as list from "./kinds/list.js";
import * as number from "./kinds/number.js";
import { short } from "./kinds/number.js";
import * as timer from "./kinds/timer.js";
import * as trend from "./kinds/trend.js";

const kinds = { bars, card, count, dial, image, lights, list, number, timer, trend };

/** `{a.b}` is `b` of `a`. @param {any} body @param {string} path */
const at = (body, path) => path.split(".").reduce((found, name) => (found != null && Object.hasOwn(Object(found), name) ? found[name] : undefined), body);

/** A text that is only `{name}` is that value, whatever it is. What is not there is nothing.
 * @param {any} text @param {any} body */
export function fill(text, body) {
  if (typeof text !== "string") return text ?? undefined;
  const whole = /^\{([^{}]+)\}$/.exec(text);
  if (whole) return at(body, whole[1]);
  return text.replace(/\{([^{}]+)\}/g, (_, path) => short(at(body, path)));
}

/** Of a list, or of names with a value each: `{ key, value }`. One that has no names in it is `{it}`. @param {any} all */
const rows = (all) => (Array.isArray(all) ? all : Object.entries(Object(all)).map(([key, value]) => ({ key, value })))
  .map((one) => (one !== null && typeof one === "object" ? one : { it: one }));

/** Two points in this part of the time at most, however often the value comes. */
const POINTS = 240;

/** @param {Record<string, any>} table @returns {{ look: import("./facts.js").Look, kinds: Record<string, any> }} */
export function drawn({ as, shows, text, value, lit, rows: where, at_most, minutes, steps, ...rest }) {
  /** @param {any} body */
  const filled = (body) => Object.fromEntries(Object.entries(rest).map(([name, one]) => [name, fill(one, body)]));
  /** What each of the rows has. @param {any} body @param {Record<string, any>} each */
  const several = (body, each) => ({ ...filled(body), rows: rows(fill(where, body)).slice(0, at_most)
    .map((row) => Object.fromEntries(Object.entries(each).map(([name, one]) => [name, fill(one, row)]))) });
  /** @type {Record<string, (body: any) => { kind: string, props: Record<string, any> }>} */
  const looks = {
    number: (body) => ({ kind: "number", props: { ...filled(body), value: fill(value, body) } }),
    dial: (body) => ({ kind: "dial", props: { ...filled(body), value: fill(value, body) } }),
    text: (body) => ({ kind: "card", props: { ...filled(body), text: fill(text, body) } }),
    image: (body) => ({ kind: "image", props: steps?.length ? { file: fill(image.reached(fill(value, body), steps), body) } : filled(body) }),
    count: (body) => ({ kind: "count", props: { ...filled(body), value: fill(value, body) } }),
    list: (body) => ({ kind: "list", props: several(body, { text, value }) }),
    bars: (body) => ({ kind: "bars", props: several(body, { text, value }) }),
    lights: (body) => ({ kind: "lights", props: several(body, { text, lit }) }),
    trend: (body) => ({ kind: "trend", props: { ...filled(body), value: fill(value, body) } }),
    timer: (body) => ({ kind: "timer", props: filled(body) }),
  };
  // The end of the fact itself. One that stays has none, so there is nothing to count down to.
  const toEnd = as === "timer" && rest.until === "end";
  const look = from({ [shows]: (body, _, end) => {
    if (!toEnd) return [looks[as](body)];
    return end === undefined ? [] : [{ kind: "timer", props: { ...filled(body), until: end } }];
  } })();
  return { look: as === "trend" ? remember(look, 60_000 * minutes) : look, kinds };
}

/** Gives each trend its points of the last `ms`. A fact that is said again is a point too, also with the same value.
 * @param {import("./facts.js").Look} look @param {number} ms @returns {import("./facts.js").Look} */
function remember(look, ms) {
  /** @type {Map<string, { body: any, points: [number, number][] }>} */
  let past = new Map();
  return (facts, now) => {
    const seen = look(facts, now);
    const bodies = new Map(facts.map(({ id, props }) => [id, props]));
    past = new Map(seen.drawn.map((one) => {
      const { body, points } = past.get(one.id) ?? { body: undefined, points: [] };
      const next = bodies.get(one.id), value = Number(one.props.value);
      if (next !== body && Number.isFinite(value)) {
        const kept = points.filter(([when]) => when > now - ms);
        if (kept.length > 1 && now - kept[kept.length - 2][0] < ms / POINTS) kept.pop();
        one.props.points = [...kept, [now, value]];
      } else {
        one.props.points = points;
      }
      one.props.ms = ms;
      return [one.id, { body: next, points: one.props.points }];
    }));
    return seen;
  };
}
