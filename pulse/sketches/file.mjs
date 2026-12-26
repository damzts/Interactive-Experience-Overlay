// Input: a text file that another program writes, such as a score or the name of a song. Arguments: the file, and a title.
import fs from "node:fs";
import { join } from "./join.mjs";

const [file, title] = process.argv.slice(2);
const say = await join();
let last;
function look() {
  let text = "";
  try {
    text = fs.readFileSync(file, "utf8").trim().slice(0, 200);
  } catch {
    // It may not be there yet.
  }
  if (text === last) return;
  last = text;
  say("file.text", { title, text });
  if (text) say("stage.put", { id: file, kind: "notice", props: { title, text } });
  else say("stage.remove", { id: file });
}
look();
setInterval(look, 1000);
