// @ts-check
// The page as OBS shows it, inside of the editor. It hears made-up facts in place of the hub's, and is told where everything is while
// that is dragged.
import { dress } from "../facts.js";
import { arrange, hear } from "../world.js";
import { moments } from "./facts.js";

/** One layout after the other. While one is on its way, only the last of the others counts. @type {Promise<void> | null} */
let busy = null;
/** @type {any} */
let next = null;

/** @param {any} layout */
function show(layout) {
  next = layout;
  busy ??= (async () => {
    while (next) {
      const now = next;
      next = null;
      await arrange(now);
      hear({ t: "none" });
    }
    busy = null;
  })();
}

/** @type {ReturnType<typeof setInterval> | undefined} */
let again;
/** Plays one of the moments, and goes on until the next one. @param {string} name @param {{ id: string, name: string, src: string | null }[]} cast */
function play(name, cast) {
  clearInterval(again);
  hear({ t: "stage", props: worn });
  const { facts, each, seconds } = moments(cast)[name];
  let round = 0;
  const put = (/** @type {any[]} */ all) => all.forEach((body) => hear({ t: "signal", topic: "stage.put", body }));
  put(facts);
  if (each) again = setInterval(() => put(each(++round)), seconds * 1000);
}

/** The theme stays when another moment comes. @type {any[]} */
let worn = [];
/** @param {string} name */
function wear(name) {
  worn = [{ id: "theme", kind: "theme", props: { name } }];
  hear({ t: "signal", topic: "stage.put", body: worn[0] });
}

Object.assign(window, { stage: { show, play, wear, dress } });
window.dispatchEvent(new Event("staged"));
