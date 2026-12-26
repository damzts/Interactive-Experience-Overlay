// Input: how busy this PC is.
import os from "node:os";
import { join } from "./join.mjs";

const times = () => os.cpus().reduce(([idle, all], { times: t }) => [idle + t.idle, all + t.idle + t.user + t.sys + t.nice + t.irq], [0, 0]);
const say = await join();
let before = times();
setInterval(() => {
  const now = times();
  const [idle, all] = [now[0] - before[0], now[1] - before[1]];
  before = now;
  const load = { processor: Math.round(100 * (1 - idle / all)), memory: Math.round(100 * (1 - os.freemem() / os.totalmem())) };
  say("pc.load", load);
  for (const [name, value] of Object.entries(load)) say("stage.put", { id: name, kind: "gauge", props: { title: name, value, most: 100, unit: "%" } });
}, 2000);
