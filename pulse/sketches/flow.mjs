// Output: who says how much. It only peeks, so the hub gives it no contents, and it cannot show or leak any.
import { join } from "./join.mjs";

const SECONDS = 10;
const said = new Map();
const say = await join(["**"], ({ from }) => {
  if (from !== process.env.PULSE_WHO) said.set(from, [...(said.get(from) ?? []), Date.now()]);
});
let last;
setInterval(() => {
  const since = Date.now() - 1000 * SECONDS;
  for (const [who, times] of said) said.set(who, times.filter((at) => at > since));
  const nodes = [...said].map(([who, times]) => ({ who, count: times.length })).sort((a, b) => a.who.localeCompare(b.who));
  const now = JSON.stringify(nodes);
  if (now === last) return;
  last = now;
  say("stage.put", { id: "flow", kind: "flow", props: { nodes } });
}, 1000);
