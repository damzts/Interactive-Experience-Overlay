# The screen

The world is one transparent web page that the hub serves on your PC. It shows what is true now: who talks, what chat voted, what Claude works on. OBS shows it over your game, and any browser shows it without one.
Nothing can be clicked in it, and it says nothing back to the hub.

`world.toml` says what is on it. The hub reads it at the start.

## Components

A component is one part of the picture, such as chat or a card. Each is on when its table is in `world.toml`.

Two of them can show the same thing, such as a vote, on the wires, in the panel and as a card. Turn on only one of them. If a component's feature
is off, the hub's window says so at the start.

Where each one is by itself:

<!-- made from the code: components -->

| Component | Needs | From the left | From the top | Width | Height | Pixels at 1920 x 1080 |
|---|---|---|---|---|---|---|
| `beat` | `[twitch]` | 61% | 51% | 14% | 6% | 269 x 65 |
| `caption` | `[persona]` | 8% | 76% | 66% | 18% | 1267 x 194 |
| `chat` | `[chat]` | 4% | 8% | 56% | 66% | 1075 x 713 |
| `chatters` | `[twitch]` | 61% | 58% | 14% | 16% | 269 x 173 |
| `crowd-grid` | `[twitch]` | 62% | 62% | 13% | 12% | 250 x 130 |
| `crowd-jar` | `[twitch]` | 62% | 62% | 13% | 12% | 250 x 130 |
| `deck` | nothing | 14% | 58% | 72% | 42% | 1382 x 454 |
| `dots` | nothing | 18% | 3% | 64% | 46% | 1229 x 497 |
| `flaps` | nothing | 25% | 3% | 50% | 31% | 960 x 335 |
| `flow` | nothing | 34% | 4% | 32% | 44% | 614 x 475 |
| `hint-card` | `[hints]` | 31% | 31% | 33% | 12% | 634 x 130 |
| `hint-tab` | `[hints]` | 4% | 1% | 23.5% | 6.5% | 451 x 70 |
| `hint-type` | `[hints]` | 4% | 1% | 23.5% | 6.5% | 451 x 70 |
| `job-card` | `[session]` or `[task]` | 66% | 4% | 32% | 22% | 614 x 238 |
| `job-rings` | `[session]` or `[task]` | 80% | 3% | 19% | 36% | 365 x 389 |
| `job-steps` | `[session]` or `[task]` | 80% | 3% | 19% | 36% | 365 x 389 |
| `moment` | nothing | 20% | 30% | 60% | 24% | 1152 x 259 |
| `now-card` | `[persona]` | 4% | 95% | 66% | 4% | 1267 x 43 |
| `orbit` | nothing | 53% | 1% | 46% | 40% | 883 x 432 |
| `panel` | nothing | 30% | 3% | 40% | 46% | 768 x 497 |
| `persona` | `[persona]` | 76% | 42% | 24% | 58% | 461 x 626 |
| `question-card` | `[desk]` | 31% | 4% | 33% | 26% | 634 x 281 |
| `question-letter` | `[desk]` | 28% | 3% | 33% | 22% | 634 x 238 |
| `question-quote` | `[desk]` | 28% | 3% | 33% | 22% | 634 x 238 |
| `raid-banner` | nothing | 0% | 34% | 61% | 14% | 1171 x 151 |
| `raid-count` | nothing | 4% | 30% | 56% | 24% | 1075 x 259 |
| `receipt` | nothing | 60% | 0% | 16% | 75% | 307 x 810 |
| `street` | `[twitch]` or `[session]` or `[task]` | 0% | 92% | 100% | 8% | 1920 x 86 |
| `ticker` | nothing | 0% | 0% | 100% | 4% | 1920 x 43 |
| `tide` | nothing | 0% | 70% | 100% | 30% | 1920 x 324 |
| `usage-coins` | `[backstage]` | 62% | 51% | 13% | 10% | 250 x 108 |
| `usage-odometer` | `[backstage]` | 62% | 51% | 13% | 10% | 250 x 108 |
| `voice-ring` | `[persona]` | 0.5% | 78% | 7% | 13% | 134 x 140 |
| `voice-wave` | `[persona]` | 8% | 94% | 66% | 5% | 1267 x 54 |
| `vote-bars` | `[vote]` | 4% | 4% | 26% | 40% | 499 x 432 |
| `vote-card` | `[vote]` | 4% | 4% | 26% | 40% | 499 x 432 |
| `vote-pie` | `[vote]` | 62% | 3% | 17% | 36% | 326 x 389 |
| `vote-race` | `[vote]` | 62% | 3% | 17% | 36% | 326 x 389 |
| `wires` | nothing | 0% | 0% | 100% | 100% | 1920 x 1080 |
| `work-card` | `[backstage]` | 66% | 27% | 32% | 14% | 614 x 151 |
| `work-sign` | `[backstage]` | 62% | 40% | 13% | 10% | 250 x 108 |
| `work-thought` | `[backstage]` | 62% | 40% | 13% | 10% | 250 x 108 |

<!-- end -->

- Places and sizes are in percent of the canvas, and text follows the height. So the page fits any canvas, and its size is only in OBS.
- To move one, set `x`, `y`, `width` and `height` in its table. What you leave out stays. The text keeps its size, except at the component's own address, where a smaller `height` makes it larger.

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
- With `boxes` in either address, such as `/?boxes`, each component has a line around it, so you see where they overlap.
- Dragging the corners in OBS stretches the finished picture, so text gets blurry. **Custom CSS** in OBS does nothing.

## What shows the flow

**The wires**, `[components.wires]`, are a telephone line over the top with a pole at the right:

- **Chat:** each message is a bird that lands on the line. The page only gets a count, never who wrote or what.
- **A persona talks:** the voice runs along the line, and the birds turn to it.
- **A vote:** a sign for each answer hangs from the line, and the one with the most votes hangs lowest.
- **A job:** it leaves over the pole as a parcel, and a tag stays there until it is back.
- **Claude:** with `[backstage]`, the box on the pole has a lamp and a meter.

**The panel**, `[components.panel]`, tells the same without scenery. While it is quiet it is a small strip, and with news it opens. Turn on this or the wires.

**The street**, `[components.street]`, is a row of houses along the bottom edge that remembers the evening until the hub ends, in counts without names. A window lights up for each sub or gift, and a lamp for some
followers. A flag is a raid, smoke a finished job, and a weather vane a vote.

**The flow**, `[components.flow]`, is a picture of the hub itself: who says something, and how much. With `alone = true`, only you see it.

**All of it in another look:** `deck`, `dots`, `flaps`, `orbit`, `receipt` and `tide` each tell what the wires tell. Turn on one of these, or the wires.

**In parts:** to choose what is told, turn on one component for each kind of news. The two in a row share a place, so take one.

| News | Components |
|---|---|
| How lively chat is | `crowd-grid`, `crowd-jar` |
| A raid | `raid-count`, `raid-banner` |
| A vote | `vote-pie`, `vote-race` |
| A session or a task | `job-steps`, `job-rings` |
| That Claude works | `work-thought`, `work-sign` |
| What Claude cost | `usage-odometer`, `usage-coins` |
| A viewer's question | `question-quote`, `question-letter` |
| A hint | `hint-tab`, `hint-type` |
| A persona's voice | `voice-wave`, `voice-ring` |

One from each row fits beside the persona and the caption. The question and the raid cover a part of chat while they are there.

`world.toml` has a line about each of the others.

## What the features show

- **`[chat]`** shows the newest messages for a short time. Only so many new lines appear in a second as can be read, so in a raid older ones are never drawn. A name has the viewer's colour, and the theme does the rest.
- **`[desk]`** opens a window with a viewer's question while a persona works on it. If a moderator removes the message, the window goes blank and closes.
- **`[backstage]`** shows that Claude works, what it thinks about, and what it used since the hub started. It never shows a question, an answer or a viewer's name. Tasks do not count.

## Themes

`theme` in `world.toml` sets the look of everything. `!theme` changes it until the hub restarts, and chat can vote on it.

## The demo

`--demo` runs a round of two minutes, always in the same order. It uses your `world.toml`, your chat settings, and the names
and pictures of your personas. It starts no voice and no mic. With `?area=` it also shows a component that is off.

Close Pulse before you start it. It has the same address, so the sources in OBS show it.

## If it does not work

| What you see | What to do |
|---|---|
| `cannot bind` | Another program uses the port, or a second hub runs. Close it, or change `bind`, also in OBS |
| `unknown host` in place of the page | You opened it at an address that is not in `origins` |
