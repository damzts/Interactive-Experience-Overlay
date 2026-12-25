# The screen

The overlay is one transparent web page that the hub serves on your PC. OBS shows it over your game. It only shows things: nothing can be clicked in it, and it
says nothing back to the hub.

`world.toml` says what is on it. The hub reads it at the start.

## Components

A component is one part of the picture, such as chat or a card. Each is on when its table is in `world.toml`.

A component reads what is true, such as "a vote is open, 9 to 5", and draws it its own way. So two of them can show the same thing, as signs on
the wire and as a card. Turn on only one of the two, or you see it twice. If a component's feature is off, the hub's window says so at the start.

This is where each one is by itself:

<!-- made from the code: components -->

| Component | Needs | From the left | From the top | Width | Height | Pixels at 1920 x 1080 |
|---|---|---|---|---|---|---|
| `caption` | `[persona]` | 8% | 76% | 66% | 18% | 1267 x 194 |
| `chat` | `[chat]` | 4% | 8% | 56% | 66% | 1075 x 713 |
| `hint-card` | `[hints]` | 31% | 31% | 33% | 12% | 634 x 130 |
| `job-card` | `[session]` or `[task]` | 66% | 4% | 32% | 22% | 614 x 238 |
| `persona` | `[persona]` | 75% | 42% | 24% | 58% | 461 x 626 |
| `question-card` | `[desk]` | 31% | 4% | 33% | 26% | 634 x 281 |
| `vote-card` | `[vote]` | 4% | 4% | 26% | 40% | 499 x 432 |
| `wires` | nothing | 0% | 0% | 100% | 100% | 1920 x 1080 |
| `work-card` | `[backstage]` | 66% | 27% | 32% | 14% | 614 x 151 |

<!-- end -->

- Places and sizes are in percent of the canvas, and text follows the height. So the page fits any canvas, and its size is only in OBS.
- Effects are behind everything, then the wires, then the rest.
- To move one, set `x`, `y`, `width` and `height` in its table. What you leave out stays. The text keeps its size.

```toml
[components.chat]
x = 4
y = 30
height = 44
```

### One source for each component

To place them in OBS yourself, add a Browser Source for each, with `?area=` and its name: `http://127.0.0.1:7777/?area=chat`. `?area=effects` has only the effects.

- The component fills that source, so its size is the width and height in OBS. The table has the pixels. A larger height makes the text larger. A larger
  width gives each line more room.
- Use these or the source with everything, not both, or you see and hear all of it twice. Voices come from `?area=persona`.
- Dragging the corners in OBS stretches the finished picture, so text gets blurry. **Custom CSS** in OBS does nothing.

## Chat lines

`[chat]` shows the newest messages for a short time. Only so many new lines appear in a second as can be read, so in a raid older ones are never drawn.
A long line is cut. Viewers keep the colours they chose on Twitch.

## The wires

`[components.wires]` is a telephone line over the top with a pole at the right. It shows nearly everything in its own way:

- **Chat:** each message is a bird that lands on the line. When the line is full, the oldest one hops for a new message. The page only gets a count, never who wrote or
  what.
- **A persona talks:** the voice runs along the line, and the birds turn to it. In a browser without sound it goes by the letters.
- **A vote:** a sign for each answer hangs from the line, and the one with the most votes hangs lowest.
- **A job:** it is packed as a parcel, leaves over the pole, and a tag stays there until it is back.
- **Claude:** with `[backstage]`, the box on the pole has a lamp and a meter.

Nothing moves without a reason. While nothing happens the page draws nothing new, so it takes no power from your game.

## Effects

An effect crosses the whole picture once and ends by itself. Rain, wind and static are long. A spark for a follower, lanterns for a sub or gift, and
fireworks for a raid are short.

You, a vote, an event, a viewer, or a line of your phrasebook can ask for one. One place decides whether it happens:

- Only one long effect at a time. Short ones pass over it.
- After its end, the same one rests for a while.
- One that does not fit is dropped and does not come later.
- What chat chose in a vote always happens.

`by` says who may bring an effect. It replaces the whole list. `least` holds back small raids and gifts, and nothing else:

```toml
viewers_rest_seconds = 120    # above the first [table]

[effects.rain]
by = ["vote", "host", "viewer"]

[effects.fireworks]
least = 5
```

With `"viewer"`, anybody in chat can type `!effect rain`. All viewers share one rest, and they never end an effect that is on. No effect is open to viewers until
you do this.

An event that you turned off in `[events]` still brings its effect. The hub says so at the start.

## Votes

`[vote]` lets chat choose the weather, which is one of the effects, or the theme. A viewer types `!1` or `!2` and nothing else. Each counts once, and the last
vote stands. With too few voters nothing changes. A tie is drawn by lot.

It asks by itself only while enough people write. The weather lasts a few minutes. A theme stays until the next vote or your `!theme`.

## Hints

`[hints]` shows one card now and then with a thing that viewers can do, such as calling a persona by name. There is a hint only for what is on. They
come only while chat is active, make room for the card of a job, and rest for a while if the thing just failed. A vote that is about to open is
announced before its turn.

## The window for a question

`[desk]` opens a window with a viewer's question while a persona works on it. There is one at a time. A question that comes meanwhile is answered without one. If
a moderator removes the message, the window goes blank and closes.

## What Claude does

`[backstage]` shows viewers that Claude works, what it thinks about, and what it used since the hub started. It never shows a question, an answer or a viewer's name.

The lamp on the pole is lit for answers and recaps, and stays dark for huddles and sessions. Tasks do not count, because nobody tells Pulse what they used. While a
session and a task are both on screen, what Claude thinks about is hidden to make room.

## Your own components, effects and themes

Put them in a folder `my-world` beside `pulse.toml`. It is laid out like `world/`, and nothing has to be built.

```
my-world/
    components/clock/component.toml  clock.js  clock.css
    effects.toml
    effects/snow.js
    themes/night.css
```

- **A component** is a folder. Turn it on with `[components.clock]`. This one counts messages, and its `clock.css` may be empty:

  ```toml
  # component.toml
  shows = ["crowd"]
  position = { x = 80, y = 85, width = 16, height = 10 }
  ```

  ```js
  // clock.js
  import { from } from "../../facts.js";
  import * as card from "../../kinds/card.js";

  export const kinds = { card };
  export default from({
    crowd: ({ messages }) => [{ kind: "card", props: { title: "Messages", text: String(messages) } }],
  });
  ```

- **An effect** is a file, and an entry in `effects.toml` like those in `world/effects.toml`.
- **A theme** sets the properties under `:root` of `world/world.css`. Then `theme = "night"` works.

Each needs a name that Pulse does not use yet. A component sees all that is on screen, so use only one that you trust.

## The demo

The demo runs a round of two minutes, always in the same order, so you can change something and compare. It uses your `world.toml`, your chat settings, and the names
and pictures of your personas. It starts no voice and no mic. With `?area=` it also shows a component that is off.

Close Pulse before you start it. It has the same address, so the sources in OBS show it.

## If it does not work

| What you see | What to do |
|---|---|
| `cannot bind` | Another program uses the port, or a second hub runs. Close it, or change `bind`, also in OBS |
| `unknown host` in place of the page | You opened it at an address that is not in `origins` |
| `is now in world.toml` | Delete `theme` and `[world]` from `pulse.toml`, and set them in `world.toml` |
| `an effect does not happen` | The reason follows on the same line |
| `no vote started` | One is open already, or you asked for something that is not in `about` |
| A name stops the start | `world.toml` has an effect or a component that does not exist. The hub lists those that do |
