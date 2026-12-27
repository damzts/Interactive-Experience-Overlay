# The screen

The world is one transparent web page that the hub serves on your PC. It shows what is true now: who talks, what chat voted, what Claude works on. OBS shows it over your game, and any browser shows it without one.
Nothing can be clicked in it, and it says nothing back to the hub.

What is on it, and where, you arrange with the mouse at `http://127.0.0.1:7777/edit`. [Views](views.md) explains it.

## Components

A component is one part of the picture, such as chat or a card.

Most show one kind of news in one look, and their name says both: `deck-vote` is a vote as playing cards, and `tide-vote` is the same vote on water. Take as many as you like, from one look or from several.
If a component's feature is off, the hub's window says so at the start.

| Look | What it is |
|---|---|
| `deck-` | playing cards |
| `dots-` | a display of round lamps |
| `flaps-` | a board of letters that flip, as in a station |
| `orbit-` | a round instrument with rings |
| `panel-` | a plain panel |
| `receipt-` | a strip of paper from a printer |
| `tide-` | things afloat on water |
| `wires-` | things that hang from a telephone line |

| News | What it shows |
|---|---|
| `-cast` | every persona, always there, so that viewers see whom they can call. It shows who thinks and who talks |
| `-chat` | the newest lines of chat |
| `-says` | what a persona says |
| `-vote` | a vote with its counts, and then what won |
| `-job` | sessions and tasks, how far each is, and how it ended |
| `-work` | what Claude thinks about |
| `-question` | a viewer's question while a persona works on it |
| `-hint` | what viewers can do |
| `-raid` | how many came with a raid |
| `-now` | what is on, with `!now` |
| `-crowd` | how lively chat is, from a count without names, and that Claude works |
| `-cost` | what the calls to Claude cost since the hub started, how many there were, and what the last one cost |

Every look has every news. `chat`, `caption` and `persona` belong to no look: the theme says how they look. Only `persona` plays the voices.

### One source for each component

To place them in OBS yourself, add a Browser Source for each, with `?area=` and its name: `http://127.0.0.1:7777/?area=chat`. `?area=effects` has only the effects.

- The component fills that source, so its size is the width and height in OBS. No view counts there.
- Use these or the source with everything, not both, or you see and hear all of it twice. Voices come from `?area=persona`.
- With `boxes` in either address, such as `/?boxes`, each component has a line around it, so you see where they overlap.
- Dragging the corners in OBS stretches the finished picture, so text gets blurry. **Custom CSS** in OBS does nothing.

## What the features show

- **`[chat]`** shows the newest messages for a short time. Only so many new lines appear in a second as can be read, so in a raid older ones are never drawn. A name has the viewer's colour, and the theme does the rest.
- **`[desk]`** shows a viewer's question while a persona works on it. If a moderator removes the message, the question goes too.
- **`[backstage]`** shows that Claude works, what it thinks about, and what it used since the hub started. It never shows a question, an answer or a viewer's name. Tasks do not count.
- **The number of viewers, the counts of the evening and the flow of the hub itself** have no component. [A table with `draw`](own.md) shows them.

## Themes

`theme` in `world.toml` sets the look of everything. `!theme` changes it until the hub restarts, and chat can vote on it.

## The demo

`--demo` runs a round of two minutes, always in the same order. It uses your `world.toml`, your chat settings, and the names
and pictures of your personas. It starts no voice and no mic. With `?area=` it shows any component.

Close Pulse before you start it. It has the same address, so the sources in OBS show it.

## If it does not work

| What you see | What to do |
|---|---|
| `cannot bind` | Another program uses the port, or a second hub runs. Close it, or change `bind`, also in OBS |
| `unknown host` in place of the page | You opened it at an address that is not in `origins` |

## How large each component is

In a view you can make it any size. To begin with, it is this large:

<!-- made from the code: components -->

| Component | Needs | Width | Height | Pixels at 1920 x 1080 |
|---|---|---|---|---|
| `caption` | `[persona]` | 66% | 18% | 1267 x 194 |
| `chat` | `[chat]` | 56% | 66% | 1075 x 713 |
| `deck-cast` | `[persona]` | 46% | 42% | 883 x 454 |
| `deck-chat` | `[chat]` | 37% | 42% | 710 x 454 |
| `deck-cost` | `[backstage]` | 19% | 42% | 365 x 454 |
| `deck-crowd` | `[twitch]` or `[backstage]` | 10% | 32% | 192 x 346 |
| `deck-hint` | `[hints]` | 19% | 42% | 365 x 454 |
| `deck-job` | `[session]` or `[task]` | 37% | 42% | 710 x 454 |
| `deck-now` | `[persona]` | 19% | 42% | 365 x 454 |
| `deck-question` | `[desk]` | 19% | 42% | 365 x 454 |
| `deck-raid` | nothing | 37% | 42% | 710 x 454 |
| `deck-says` | `[persona]` | 19% | 42% | 365 x 454 |
| `deck-vote` | `[vote]` | 51% | 42% | 979 x 454 |
| `deck-work` | `[backstage]` | 25% | 42% | 480 x 454 |
| `dots-cast` | `[persona]` | 28% | 50% | 538 x 540 |
| `dots-chat` | `[chat]` | 36% | 28% | 691 x 302 |
| `dots-cost` | `[backstage]` | 36% | 20% | 691 x 216 |
| `dots-crowd` | `[twitch]` or `[backstage]` | 30% | 11% | 576 x 119 |
| `dots-hint` | `[hints]` | 46% | 18% | 883 x 194 |
| `dots-job` | `[session]` or `[task]` | 46% | 30% | 883 x 324 |
| `dots-now` | `[persona]` | 46% | 16% | 883 x 173 |
| `dots-question` | `[desk]` | 46% | 26% | 883 x 281 |
| `dots-raid` | nothing | 30% | 16% | 576 x 173 |
| `dots-says` | `[persona]` | 46% | 26% | 883 x 281 |
| `dots-vote` | `[vote]` | 46% | 30% | 883 x 324 |
| `dots-work` | `[backstage]` | 46% | 18% | 883 x 194 |
| `flaps-cast` | `[persona]` | 50% | 22% | 960 x 238 |
| `flaps-chat` | `[chat]` | 50% | 28% | 960 x 302 |
| `flaps-cost` | `[backstage]` | 50% | 15% | 960 x 162 |
| `flaps-crowd` | `[twitch]` or `[backstage]` | 50% | 6% | 960 x 65 |
| `flaps-hint` | `[hints]` | 50% | 15% | 960 x 162 |
| `flaps-job` | `[session]` or `[task]` | 50% | 28% | 960 x 302 |
| `flaps-now` | `[persona]` | 50% | 12% | 960 x 130 |
| `flaps-question` | `[desk]` | 50% | 19% | 960 x 205 |
| `flaps-raid` | nothing | 50% | 25% | 960 x 270 |
| `flaps-says` | `[persona]` | 50% | 19% | 960 x 205 |
| `flaps-vote` | `[vote]` | 50% | 28% | 960 x 302 |
| `flaps-work` | `[backstage]` | 50% | 15% | 960 x 162 |
| `orbit-cast` | `[persona]` | 46% | 30% | 883 x 324 |
| `orbit-chat` | `[chat]` | 40% | 38% | 768 x 410 |
| `orbit-cost` | `[backstage]` | 42% | 22% | 806 x 238 |
| `orbit-crowd` | `[twitch]` or `[backstage]` | 22% | 39% | 422 x 421 |
| `orbit-hint` | `[hints]` | 38% | 16% | 730 x 173 |
| `orbit-job` | `[session]` or `[task]` | 46% | 40% | 883 x 432 |
| `orbit-now` | `[persona]` | 32% | 16% | 614 x 173 |
| `orbit-question` | `[desk]` | 42% | 26% | 806 x 281 |
| `orbit-raid` | nothing | 22% | 39% | 422 x 421 |
| `orbit-says` | `[persona]` | 42% | 20% | 806 x 216 |
| `orbit-vote` | `[vote]` | 46% | 40% | 883 x 432 |
| `orbit-work` | `[backstage]` | 36% | 16% | 691 x 173 |
| `panel-cast` | `[persona]` | 20% | 30% | 384 x 324 |
| `panel-chat` | `[chat]` | 34% | 28% | 653 x 302 |
| `panel-cost` | `[backstage]` | 22% | 17% | 422 x 184 |
| `panel-crowd` | `[twitch]` or `[backstage]` | 24% | 6% | 461 x 65 |
| `panel-hint` | `[hints]` | 30% | 13% | 576 x 140 |
| `panel-job` | `[session]` or `[task]` | 34% | 26% | 653 x 281 |
| `panel-now` | `[persona]` | 30% | 7% | 576 x 76 |
| `panel-question` | `[desk]` | 34% | 20% | 653 x 216 |
| `panel-raid` | nothing | 16% | 10% | 307 x 108 |
| `panel-says` | `[persona]` | 36% | 22% | 691 x 238 |
| `panel-vote` | `[vote]` | 32% | 34% | 614 x 367 |
| `panel-work` | `[backstage]` | 30% | 13% | 576 x 140 |
| `persona` | `[persona]` | 24% | 58% | 461 x 626 |
| `receipt-cast` | `[persona]` | 16% | 48% | 307 x 518 |
| `receipt-chat` | `[chat]` | 16% | 46% | 307 x 497 |
| `receipt-cost` | `[backstage]` | 16% | 22% | 307 x 238 |
| `receipt-crowd` | `[twitch]` or `[backstage]` | 16% | 20% | 307 x 216 |
| `receipt-hint` | `[hints]` | 16% | 24% | 307 x 259 |
| `receipt-job` | `[session]` or `[task]` | 16% | 46% | 307 x 497 |
| `receipt-now` | `[persona]` | 16% | 18% | 307 x 194 |
| `receipt-question` | `[desk]` | 16% | 38% | 307 x 410 |
| `receipt-raid` | nothing | 16% | 20% | 307 x 216 |
| `receipt-says` | `[persona]` | 16% | 36% | 307 x 389 |
| `receipt-vote` | `[vote]` | 16% | 46% | 307 x 497 |
| `receipt-work` | `[backstage]` | 16% | 24% | 307 x 259 |
| `tide-cast` | `[persona]` | 46% | 40% | 883 x 432 |
| `tide-chat` | `[chat]` | 60% | 28% | 1152 x 302 |
| `tide-cost` | `[backstage]` | 30% | 24% | 576 x 259 |
| `tide-crowd` | `[twitch]` or `[backstage]` | 50% | 24% | 960 x 259 |
| `tide-hint` | `[hints]` | 40% | 22% | 768 x 238 |
| `tide-job` | `[session]` or `[task]` | 44% | 30% | 845 x 324 |
| `tide-now` | `[persona]` | 34% | 22% | 653 x 238 |
| `tide-question` | `[desk]` | 44% | 28% | 845 x 302 |
| `tide-raid` | nothing | 30% | 26% | 576 x 281 |
| `tide-says` | `[persona]` | 44% | 26% | 845 x 281 |
| `tide-vote` | `[vote]` | 60% | 32% | 1152 x 346 |
| `tide-work` | `[backstage]` | 40% | 22% | 768 x 238 |
| `wires-cast` | `[persona]` | 46% | 44% | 883 x 475 |
| `wires-chat` | `[chat]` | 38% | 38% | 730 x 410 |
| `wires-cost` | `[backstage]` | 32% | 30% | 614 x 324 |
| `wires-crowd` | `[twitch]` or `[backstage]` | 44% | 22% | 845 x 238 |
| `wires-hint` | `[hints]` | 34% | 24% | 653 x 259 |
| `wires-job` | `[session]` or `[task]` | 50% | 34% | 960 x 367 |
| `wires-now` | `[persona]` | 32% | 24% | 614 x 259 |
| `wires-question` | `[desk]` | 38% | 32% | 730 x 346 |
| `wires-raid` | nothing | 36% | 26% | 691 x 281 |
| `wires-says` | `[persona]` | 38% | 30% | 730 x 324 |
| `wires-vote` | `[vote]` | 56% | 36% | 1075 x 389 |
| `wires-work` | `[backstage]` | 34% | 24% | 653 x 259 |

<!-- end -->
