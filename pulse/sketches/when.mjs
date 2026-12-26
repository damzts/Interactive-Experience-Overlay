// Hub feature, tried as a program: "when this is said, say that", from when.json. Nothing to write in code.
import fs from "node:fs";
import { join } from "./join.mjs";

const rules = JSON.parse(fs.readFileSync("when.json", "utf8")).map((rule) => ({ ...rule, next: 0 }));
/** Puts values of the signal where a text has {name}. */
const fill = (part, body) => {
  if (typeof part === "string") return part.replace(/\{(\w+)\}/g, (_, name) => String(body[name] ?? ""));
  if (Array.isArray(part)) return part.map((one) => fill(one, body));
  return part && typeof part === "object" ? Object.fromEntries(Object.entries(part).map(([key, value]) => [key, fill(value, body)])) : part;
};
const say = await join([...new Set(rules.map(({ hear }) => hear))], ({ topic, body, n }) => {
  for (const rule of rules) {
    if (rule.hear !== topic || Date.now() < rule.next) continue;
    if (rule.above && !(body?.[rule.above.name] > rule.above.than)) continue;
    rule.next = Date.now() + 1000 * (rule.rest_seconds ?? 0);
    say(rule.say, fill(rule.body, body ?? {}), n);
  }
});
