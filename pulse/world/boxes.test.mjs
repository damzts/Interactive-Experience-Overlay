// Shows every component in boxes of several shapes in a real browser, and looks at the picture: it stays in its box, and is there.
// `SHOTS=<folder>` keeps the pictures, and `ONLY=chat,wires` looks at those alone.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { test } from "node:test";
import { inflateSync } from "node:zlib";
import { startOf } from "./edit/model.js";

const ROOT = import.meta.dirname, WIDE = [960, 540], UPRIGHT = [540, 960];
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
/** What is drawn so far outside is a mistake, in pixels, and what is lighter than this is a shadow or a glow. */
const NEAR = 8, SOLID = 160;
/** The picture of a persona moves while it talks. */
const MOVES = { persona: 40 };
/** An empty jar is not seen, and the first message comes after a second. In milliseconds. */
const LATER = { "crowd-jar": 2300 };
/** So many pages at once, because most of the time they wait. */
const PAGES = 3;

/** Each has a page of its own, at this place in the picture. Without `box` it is its own size. */
const SHAPES = [
  { name: "own size", canvas: WIDE, left: 0, top: 0 },
  { name: "narrow", canvas: WIDE, left: 960, top: 0, box: [14, 76] },
  { name: "flat", canvas: WIDE, left: 0, top: 540, box: [80, 14] },
  { name: "large", canvas: WIDE, left: 960, top: 540, box: [88, 84] },
  { name: "upright", canvas: UPRIGHT, left: 1920, top: 0 },
  { name: "upright and tall", canvas: UPRIGHT, left: 2460, top: 0, box: [60, 70] },
];
const PAGE = [3000, 1080];
const atOf = (one, { canvas, box }) => (one.size && box ? { x: (100 - box[0]) / 2, y: (100 - box[1]) / 2, width: box[0], height: box[1] } : startOf(one, canvas));

/** An inline table of plain values. */
const table = (text) => JSON.parse(`{${text.replace(/([a-z_]+) = /g, '"$1": ')}}`);
const components = readdirSync(join(ROOT, "components")).map((name) => {
  const text = readFileSync(join(ROOT, "components", name, "component.toml"), "utf8");
  const [size, draw] = ["size", "draw"].map((key) => new RegExp(`^${key} = \\{(.*)\\}`, "m").exec(text)?.[1]);
  const set = /^set = "(.*)"/m.exec(text)?.[1];
  return { name, size: size ? table(size) : null, scales: !/^scales = false/m.test(text), ...(set && { set }), ...(draw && { draw: table(draw) }) };
}).filter(({ name }) => !process.env.ONLY || process.env.ONLY.split(",").includes(name));

const BROWSERS = ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"];
const browser = BROWSERS.find(existsSync);

const TYPES = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html; charset=utf-8" };
const PICTURE = `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="900"><rect width="600" height="900" rx="90" fill="#5b6cff"/></svg>`;
const FRAMES = SHAPES.map(({ canvas: [w, h], left, top }) => `<iframe src="/edit/stage.html?try" style="position:absolute;border:0;left:${left}px;top:${top}px;width:${w}px;height:${h}px"></iframe>`).join("");
const server = createServer((req, res) => {
  const path = normalize(new URL(req.url, "http://pulse").pathname).replaceAll("\\", "/");
  const send = (type, body) => res.writeHead(200, { "content-type": type }).end(body);
  if (path === "/") return send(TYPES[".html"], `<!doctype html><body style="margin:0">${FRAMES}`);
  if (path === "/media/persona.svg") return send("image/svg+xml", PICTURE);
  if (existsSync(join(ROOT, path))) return send(TYPES[extname(path)] ?? "application/octet-stream", readFileSync(join(ROOT, path)));
  res.writeHead(404).end();
});

/** The pixels of a PNG with 8 bits for each of red, green, blue and alpha. */
function pixels(png) {
  const [width, height] = [png.readUInt32BE(16), png.readUInt32BE(20)], parts = [];
  assert.deepEqual([png[24], png[25]], [8, 6]);
  for (let at = 8; at < png.length; at += 12 + png.readUInt32BE(at)) if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + png.readUInt32BE(at)));
  const raw = inflateSync(Buffer.concat(parts)), row = width * 4, out = Buffer.alloc(row * height);
  for (let y = 0; y < height; y++) {
    const how = raw[y * (row + 1)], from = y * (row + 1) + 1, to = y * row;
    for (let x = 0; x < row; x++) {
      const a = x < 4 ? 0 : out[to + x - 4], b = y ? out[to + x - row] : 0, c = x < 4 || !y ? 0 : out[to + x - row - 4];
      let like = 0;
      if (how === 1) like = a;
      else if (how === 2) like = b;
      else if (how === 3) like = (a + b) >> 1;
      else if (how === 4) {
        const p = Math.abs(b - c), q = Math.abs(a - c), r = Math.abs(a + b - 2 * c);
        like = p <= q && p <= r ? a : q <= r ? b : c;
      }
      out[to + x] = raw[from + x] + like;
    }
  }
  return { width, alpha: (x, y) => out[(y * width + x) * 4 + 3] };
}

/** What is wrong with one of the shapes in the picture, or nothing. */
function judge({ width, alpha }, one, shape) {
  const at = atOf(one, shape) ?? { x: 0, y: 0, width: 100, height: 100 }, [w, h] = shape.canvas;
  const [l, t, r, b] = [(at.x * w) / 100, (at.y * h) / 100, ((at.x + at.width) * w) / 100, ((at.y + at.height) * h) / 100];
  assert.equal(width, PAGE[0]);
  const over = { left: 0, top: 0, right: 0, bottom: 0 };
  const near = MOVES[one.name] ?? NEAR;
  let outside = 0, inside = 0;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (alpha(shape.left + x, shape.top + y) < SOLID) continue;
    if (l - x <= near && t - y <= near && x - r <= near && y - b <= near) { inside++; continue; }
    const far = { left: l - x, top: t - y, right: x - r, bottom: y - b };
    outside++;
    for (const side of Object.keys(far)) over[side] = Math.max(over[side], Math.round(far[side]));
  }
  if (inside < 60) return "nothing is there";
  return outside > 12 ? `${outside} pixels outside: ${Object.entries(over).filter(([, n]) => n > near).map(([side, n]) => `${side} ${n}`).join(", ")}` : "";
}

async function open(url) {
  const dir = mkdtempSync(join(tmpdir(), "pulse-boxes-"));
  const run = spawn(browser, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}`, "--no-first-run", "--hide-scrollbars", ...(process.env.CI ? ["--no-sandbox"] : []), "about:blank"], { stdio: "ignore" });
  const file = join(dir, "DevToolsActivePort");
  let port = "";
  for (let i = 0; i < 200 && !port; i++) {
    await wait(100);
    if (existsSync(file)) [port] = readFileSync(file, "utf8").split("\n");
  }
  return { page: () => show(port, url), async close() {
    const gone = once(run, "exit");
    const { webSocketDebuggerUrl } = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(), socket = new WebSocket(webSocketDebuggerUrl);
    await once(socket, "open");
    socket.send(JSON.stringify({ id: 1, method: "Browser.close" }));
    await gone;
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  } };
}

async function show(port, url) {
  // A window of its own, because a tab behind another one stands still.
  const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(), root = new WebSocket(version.webSocketDebuggerUrl);
  await once(root, "open");
  root.send(JSON.stringify({ id: 1, method: "Target.createTarget", params: { url: "about:blank", newWindow: true } }));
  const [{ data: made }] = await once(root, "message"), { targetId } = JSON.parse(made).result;
  root.close();
  const socket = new WebSocket(`ws://127.0.0.1:${port}/devtools/page/${targetId}`), due = new Map(), errors = [];
  await once(socket, "open");
  socket.addEventListener("message", ({ data }) => {
    const { id, method, params, result } = JSON.parse(data);
    due.get(id)?.(result);
    if (method === "Runtime.exceptionThrown") errors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
  });
  let n = 0;
  const call = (method, params = {}) => new Promise((done) => { due.set(++n, done); socket.send(JSON.stringify({ id: n, method, params })); });
  await call("Runtime.enable");
  await call("Emulation.setDeviceMetricsOverride", { width: PAGE[0], height: PAGE[1], deviceScaleFactor: 1, mobile: false });
  await call("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
  await call("Page.navigate", { url });
  const say = async (expression) => {
    const { result, exceptionDetails } = await call("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    assert.equal(exceptionDetails, undefined, JSON.stringify(exceptionDetails));
    return result.value;
  };
  for (let i = 0; i < 100 && !(await say(`frames.length === ${SHAPES.length} && [...Array(frames.length).keys()].every((i) => frames[i].stage)`)); i++) await wait(100);
  return { say, errors, shot: async () => Buffer.from((await call("Page.captureScreenshot", { format: "png" })).data, "base64") };
}

test("every component stays in its box, whatever its shape", { skip: !browser && !process.env.CI && "there is no browser" }, async () => {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const run = await open(`http://127.0.0.1:${server.address().port}/`), wrong = [], left = [...components];
  const cast = ["Ene", "Shintaro", "Konoha"].map((name) => ({ id: name.toLowerCase(), name, src: "/media/persona.svg" }));
  const look = async () => {
    const page = await run.page();
    for (let one = left.shift(); one; one = left.shift()) {
      const layouts = SHAPES.map((shape) => ({ components, views: [{ name: "wide", canvas: shape.canvas, sound: false, components: [{ name: one.name, at: atOf(one, shape), text: 1 }] }] }));
      await page.say(`${JSON.stringify(layouts)}.forEach((layout, i) => { frames[i].stage.show(layout); frames[i].stage.play("everything", ${JSON.stringify(cast)}); })`);
      // Until what enters is in its place.
      await wait(LATER[one.name] ?? 1500);
      const png = await page.shot(), picture = pixels(png);
      if (process.env.SHOTS) writeFileSync(join(process.env.SHOTS, `${one.name}.png`), png);
      for (const shape of SHAPES) {
        const why = judge(picture, one, shape);
        if (why) wrong.push(`${one.name}, ${shape.name}: ${why}`);
      }
    }
    assert.deepEqual(page.errors, []);
  };
  try {
    await Promise.all(Array.from({ length: PAGES }, look));
  } finally {
    await run.close();
    server.close();
  }
  assert.equal(wrong.length, 0, `\n${wrong.sort().join("\n")}`);
});
