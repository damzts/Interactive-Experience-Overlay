# The screen

The overlay is one transparent web page that the hub serves on your PC. OBS shows it over your game. Nothing can be clicked in it, and it says
nothing back to the hub.

`world.toml` says what is on it. The hub reads it at the start.

## Components

A component is one part of the picture, such as chat or a card. Each is on when its table is in `world.toml`.

Two of them can show the same thing, such as a vote, on the wires, in the panel and as a card. Turn on only one of them. If a component's feature
is off, the hub's window says so at the start.

Where each one is by itself:

<!-- made from the code: components -->

| Component | Needs | From the left | From the top | Width | Height | Pixels at 1920 x 1080 |
|---|---|---|---|---|---|---|
| `caption` | `[persona]` | 8% | 76% | 66% | 18% | 1267 x 194 |
| `chat` | `[chat]` | 4% | 8% | 56% | 66% | 1075 x 713 |
| `flow` | nothing | 34% | 4% | 32% | 44% | 614 x 475 |
| `hint-card` | `[hints]` | 31% | 31% | 33% | 12% | 634 x 130 |
| `job-card` | `[session]` or `[task]` | 66% | 4% | 32% | 22% | 614 x 238 |
| `now-card` | `[persona]` | 4% | 95% | 66% | 4% | 1267 x 43 |
| `panel` | nothing | 30% | 3% | 40% | 46% | 768 x 497 |
| `persona` | `[persona]` | 75% | 42% | 24% | 58% | 461 x 626 |
| `question-card` | `[desk]` | 31% | 4% | 33% | 26% | 634 x 281 |
| `street` | `[twitch]` or `[session]` or `[task]` | 0% | 92% | 100% | 8% | 1920 x 86 |
| `vote-card` | `[vote]` | 4% | 4% | 26% | 40% | 499 x 432 |
| `wires` | nothing | 0% | 0% | 100% | 100% | 1920 x 1080 |
| `work-card` | `[backstage]` | 66% | 27% | 32% | 14% | 614 x 151 |

<!-- end -->

- Places and sizes are in percent of the canvas, and text follows the height. So the page fits any canvas, and its size is only in OBS.
- The street is behind everything, then effects, the wires, and the rest.
- To move one, set `x`, `y`, `width` and `height` in its table. What you leave out stays. The text keeps its size.

```toml
[components.chat]
x = 4
y = 30
height = 44
```

### One source for each component

To place them in OBS yourself, add a Browser Source for each, with `?area=` and its name: `http://127.0.0.1:7777/?area=chat`. `?area=effects` has only the effects.

- The component fills that source, so its size is the width and height in OBS. A larger height makes the text larger, and a larger
  width gives each line more room.
- Use these or the source with everything, not both, or you see and hear all of it twice. Voices come from `?area=persona`.
- With `alone = true` in its table, a component is only at its own address, and not on the page with everything.
- Dragging the corners in OBS stretches the finished picture, so text gets blurry. **Custom CSS** in OBS does nothing.

## Chat lines

`[chat]` shows the newest messages for a short time. Only so many new lines appear in a second as can be read, so in a raid older ones are never drawn.
A long line is cut.

## The wires

`[components.wires]` is a telephone line over the top with a pole at the right. It shows nearly everything in its own way:

- **Chat:** each message is a bird that lands on the line. The page only gets a count, never who wrote or what.
- **A persona talks:** the voice runs along the line, and the birds turn to it.
- **A vote:** a sign for each answer hangs from the line, and the one with the most votes hangs lowest.
- **A job:** it leaves over the pole as a parcel, and a tag stays there until it is back.
- **Claude:** with `[backstage]`, the box on the pole has a lamp and a meter.

While nothing happens the page draws nothing new, so it takes no power from your game.

## The panel

`[components.panel]` tells the same as the wires, without scenery. Turn on one of the two.

- **While it is quiet** it is a small strip that moves with each message and each voice, and with wind and rain.
- **With news it opens.** What matters most is large, and each other thing is one line below it.

## The street

`[components.street]` is a row of houses along the bottom edge. It begins with a few dark roofs, and remembers the evening until
the hub ends, in counts without names:

- **A window** lights up for each sub or gift, and **a lamp** for some followers.
- **A flag** is a raid, **smoke** a finished job, and **a weather vane** a vote.
- More of anything brings more houses.

## Effects

An effect crosses the whole picture once and ends by itself. Rain, wind and static are long. A spark for a follower, lanterns for a sub or gift, and
fireworks for a raid are short.

The rest heeds the weather. In the wind chat leans and the line sways, and in the rain it drips.

You, a vote, an event, a viewer, or a line of your phrasebook can ask for one. One place decides whether it happens:

- Only one long effect at a time. Short ones pass over it.
- After its end, the same one rests for a while.
- One that does not fit is dropped.
- What chat chose in a vote always happens.
- A new cause adds to a short one that is on, and its time begins again, up to a limit.

A short one is as big as its cause: a lantern for each gift, more rockets for a bigger raid. Colours come from the theme.

`by` says who may bring an effect. It replaces the whole list. `least` holds back small raids and gifts, and nothing else:

```toml
viewers_rest_seconds = 120    # above the first [table]

[effects.rain]
by = ["vote", "host", "viewer"]

[effects.fireworks]
least = 5
```

With `"viewer"`, anybody in chat can type `!effect rain`. All viewers share one rest, and they never end one that is on or add to it. No effect is open to viewers until
you do this.

With `"program"`, a program or a rule of yours may bring it. It says `world.ask` with `{ effect: "rain" }`, and `size` if it likes. Its pass has to allow that topic. It always counts as a program, whatever it says of itself.

An event that you turned off in `[events]` still brings its effect.

## Votes

`[vote]` lets chat choose the weather, which is one of the effects, or the theme. A viewer types `!1` or `!2` and nothing else. Each counts once, and the last
vote stands. With too few voters nothing changes. A tie is drawn by lot.

`!vote` opens one at once. A `[[when]]` with `do = "!vote"` announces one first, and it opens a little later. With `if = { chat.viewers = 3 }` it asks only while enough people write. The weather lasts a few minutes. A theme stays until the next vote or your `!theme`.

## Hints

`[hints]` shows a card on `!hint`, or when a `[[when]]` asks for one, with a thing that viewers can do, such as calling a persona by name. There is a hint only for what is on. They
make room for the card of a job, and rest for a while if the thing just failed. A vote that a rule asks for is
announced here.

## The window for a question

`[desk]` opens a window with a viewer's question while a persona works on it. There is one at a time. A question that comes meanwhile is answered without one. If
a moderator removes the message, the window goes blank and closes.

## What Claude does

`[backstage]` shows viewers that Claude works, what it thinks about, and what it used since the hub started. It never shows a question, an answer or a viewer's name.

The lamp on the pole is lit for answers and recaps, and stays dark for sessions. Tasks do not count. While a
session and a task are both on screen, what Claude thinks about is hidden to make room.

## The demo

The demo runs a round of two minutes, always in the same order. It uses your `world.toml`, your chat settings, and the names
and pictures of your personas. It starts no voice and no mic. With `?area=` it also shows a component that is off.

Close Pulse before you start it. It has the same address, so the sources in OBS show it.

## If it does not work

| What you see | What to do |
|---|---|
| `cannot bind` | Another program uses the port, or a second hub runs. Close it, or change `bind`, also in OBS |
| `unknown host` in place of the page | You opened it at an address that is not in `origins` |
| `no vote started` | One is open already, or you asked for something that is not in `about` |
