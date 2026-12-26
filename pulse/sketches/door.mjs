// Input: anything that can send a web request. A POST to /lamp becomes the signal `door.lamp`. Argument: a word that it must bring.
import http from "node:http";
import { join } from "./join.mjs";

const [word] = process.argv.slice(2);
const MOST = 4096;
const say = await join();
http.createServer(async (req, res) => {
  const answer = (code, why = "") => res.writeHead(code).end(why);
  const name = /^\/([a-z0-9]{1,30})$/.exec(req.url ?? "")?.[1];
  // A web page cannot send this header to another address without being asked first, and nobody answers that here.
  if (!word || req.headers["x-word"] !== word) return answer(403, "the header x-word is missing or wrong");
  if (req.method !== "POST" || !name) return answer(404, "POST to a name of small letters");
  let text = "";
  for await (const part of req) if ((text += part).length > MOST) return answer(413);
  try {
    say(`door.${name}`, JSON.parse(text || "{}"));
    answer(204);
  } catch {
    answer(400, "this is not JSON");
  }
}).listen(7790, "127.0.0.1");
