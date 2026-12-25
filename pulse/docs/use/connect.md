# Connect a program

Anything that opens a WebSocket can join Pulse, in any language. This page connects a thermometer and shows it on screen. It needs no Twitch, no Claude and no
persona, only Pulse and [Node](https://nodejs.org) 22 or newer.

## 1. Give it a pass

A pass says who may join, and what that program may say and hear. In `pulse.toml`:

```toml
[[pass]]
who = "thermometer"
key = "any-long-word"
say = ["room.heat", "stage.put"]
```

`room.heat` is a **topic**, the name of a kind of news. You make it up: words with dots between them. `stage.put` is one that the hub knows, and puts something on screen.

## 2. Write it

`thermometer.mjs`:

```js
const hub = new WebSocket("ws://127.0.0.1:7777/ws");
const send = (frame) => hub.send(JSON.stringify(frame));
const say = (topic, body) => send({ t: "say", topic, body });

hub.onopen = () => send({ t: "join", v: 1, who: "thermometer", key: "any-long-word" });
hub.onmessage = ({ data }) => {
  const got = JSON.parse(data);
  if (got.t === "nope") console.log("refused:", got.why);
  if (got.t === "ready") setInterval(measure, 2000);
};

function measure() {
  const celsius = 20 + Math.round(Math.random() * 5);
  say("room.heat", { celsius });
  say("stage.put", { id: "room", kind: "room", props: { celsius } });
}
```

The first `say` is news, for other programs. The second is what is true now, for the page. It says *what*, and never how it looks.

## 3. Show it

A **component** draws it. Make the folder `my-world/components/room` beside `pulse.toml`, with an empty `room.css` and these two files.

`component.toml`:

```toml
shows = ["room"]
position = { x = 4, y = 4, width = 24, height = 14 }
```

`room.js`:

```js
import { from } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({
  room: ({ celsius }) => [{ kind: "card", props: { title: "Room", text: `${celsius} °C` } }],
});
```

Then turn it on in `world.toml` with `[components.room]`.

## 4. Run it

Start the hub again, run `node thermometer.mjs`, and open `http://127.0.0.1:7777`.

## Let another program hear it

It needs its own pass, with `hear = ["room.heat"]`. It asks for the topic when it joins, and gets each reading as a signal:

```js
send({ t: "join", v: 1, who: "fan", key: "another-long-word", hear: ["room.heat"] });
// and in onmessage:
if (got.t === "signal") console.log(got.body.celsius);
```

The thermometer does not change, and does not know that the fan is there. If what you say comes from something you heard, add its number: `{ t: "say", topic, body, re: got.n }`. Then
the hub knows the cause.

## Good to know

- A pass is a door. The hub refuses whatever it does not name, and `nope` says why. Give each program its own.
- If only this program may say a topic, add `sole = ["room.heat"]` to its pass. The hub then does not start with a second pass that may say it.
- If the connection closes, join again. What you put on screen stays there. To let it go by itself, add `ttl_ms` beside `props`.
- `*` stands for one word of a topic, and `**` at its end for all that follow: `room.*`, `room.**`.
- What comes with Pulse uses the same topics, so your program can hear chat too. They are all in the [list of nodes and topics](../nodes.md).
