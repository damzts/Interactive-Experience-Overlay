# Your own programs

Anything that opens a WebSocket can join Pulse, in any language. That is how you bring in what Pulse does not know: the chat of another platform, an API that you ask now and then, a sensor. Your program gets the
information and tells the hub. Rules, personas and the world can use it from then on.

This page connects a thermometer and shows it on screen. It needs no Twitch, no Claude and no
persona, only Pulse and [Node](https://nodejs.org) 22 or newer.

## 1. Give it a pass

A pass says who may join, and what that program may say and hear. In `pulse.toml`, which needs nothing else:

```toml
[[pass]]
who = "thermometer"
run = ["node", "thermometer.mjs"]
say = ["room.heat", "stage.put"]
```

The hub starts what is in `run`, in the folder of `pulse.toml`, and starts it again if it ends.

`room.heat` is a **topic**, the name of a kind of news. You make it up: words with dots between them. `stage.put` is one that the hub knows, and puts something on screen.

## 2. Write it

`thermometer.mjs`, beside `pulse.toml`. The hub hands it the address, its name and a key:

```js
const { PULSE_URL, PULSE_WHO, PULSE_KEY } = process.env;
const hub = new WebSocket(PULSE_URL);
const send = (frame) => hub.send(JSON.stringify(frame));
const say = (topic, body) => send({ t: "say", topic, body });

hub.onopen = () => send({ t: "join", v: 1, who: PULSE_WHO, key: PULSE_KEY });
hub.onclose = () => process.exit();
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

`onclose` matters: without it the program would run on after the hub has ended.

The first `say` is news, for other programs. The second is what is true now, for the page. It says *what*, and never how it looks.
The same `id` again changes it, and what you leave out stays as it was.

## 3. Show it

A **component** draws it. In `world.toml`, a table is enough:

```toml
[components.room]
x = 4
y = 4
[components.room.draw]
shows = "room"
as = "number"
title = "Room"
value = "{celsius}"
unit = "°C"
```

`shows` is the `kind` that the program said, and `{celsius}` is a value in its `props`. Besides a number there are a dial, a text, a picture, a list, bars, lights, a trend and a timer. [Show your own
things](../world/own.md) explains them, and how to draw something of your own.

## 4. Run it

Start the hub again and open `http://127.0.0.1:7777`. What the program prints is in the hub's window. With `--watch` you also see there what is said, and by whom.

## Let another program hear it

It needs its own pass, with `hear = ["room.heat"]`. It asks for the topic when it joins, and gets each reading as a signal:

```js
send({ t: "join", v: 1, who: PULSE_WHO, key: PULSE_KEY, hear: ["room.heat"] });
// and in onmessage:
if (got.t === "signal") console.log(got.body.celsius);
```

The thermometer does not change, and does not know that anybody listens. If what you say comes from something you heard, add its number: `{ t: "say", topic, body, re: got.n }`. Then
the hub knows the cause.

## Start it yourself

While you write a program, or if it runs on its own, leave out `run` and give its pass a key: `key = "any-long-word"`. Then the program needs the address `ws://127.0.0.1:7777/ws`,
its name and that key from you.

## Good to know

- A pass is a door. The hub refuses whatever it does not name, and `nope` says why. Give each program its own.
- If only this program may say a topic, add `sole = ["room.heat"]` to its pass. The hub then does not start with a second pass that may say it.
- **What a program put on screen goes when it leaves.** At once if the hub started it, and otherwise after a few seconds in which it may join again. With `keeps = true` in its pass
  it stays, which a script that shows something and ends needs. To let something go by itself, add `ttl_ms` beside `props`.
- With `peek` in place of `hear`, it learns that something was said and not what.
- To do the job of something that comes with Pulse, such as the vote, leave its table out and give your program its name and those topics.
- If it keeps or shows what viewers write, let it hear `twitch.removed` too, and forget what a moderator took away.
- `*` stands for one word of a topic, and `**` at its end for all that follow: `room.*`, `room.**`.
- What comes with Pulse uses the same topics, so your program can hear chat too. They are all in the [list of nodes and topics](../nodes.md).

## If it does not work

| What you see | What to do |
|---|---|
| Nothing on screen | Look for `was refused` in the hub's window. Then see that a table in `world.toml` draws the `kind` that the program says |
| `stopped, starting it again` | The program ended. The lines above that say why, if it printed anything |
