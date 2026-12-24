# The overlay

The overlay is one web page, `http://127.0.0.1:7777`, that the hub serves on your PC. OBS shows it as a Browser Source. It is
transparent, and it only shows things: nothing can be clicked in it.

## Add it to OBS

1. In OBS add a **Browser** source.
2. Set **URL** to `http://127.0.0.1:7777`.
3. Set **Width** and **Height** to the size of your canvas, such as 1920 and 1080.

## See it without a stream

`cargo run --release -p pulse-hub -- --demo`

The overlay then shows made-up viewers who chat, vote, follow, subscribe and raid, a job for Claude, and a character who answers and
sums up chat. A round takes two minutes and always has the same order, so you can place the overlay, change something, and compare.

1. Close Pulse if it is running. The demo has the same address, so the sources that you have in OBS show it.
2. Start the demo, and place the sources in OBS.
3. Press Ctrl+C in its window, and start Pulse as usual.

It works without a `pulse.toml`. If there is one, your chat settings, and the names and pictures of your personas are used,
and nothing else in it. Your `world.toml` counts, so the source with everything has your own components and theme. In the demo
`?area=` also shows a component that is off, so that you can try each one. The demo's window says which are off. Turn on the table of each
that you want to keep, or its source is empty on a stream. Effects are shorter than on a stream, so that all of them fit in a round.

It does not connect to Twitch, Claude or GitHub, costs nothing, keeps nothing, and starts no voice and no mic. So it does not show your
own words, and nothing is heard.

## How big the canvas is

The page has no size of its own. It fills the Browser Source, so **Width** and **Height** in OBS are the size of the canvas.
You can change them at any time. The size of the canvas is in no file.

- Every component has a place and a size in percent of the canvas, so it moves and grows with it.
- Text and other small things follow only the height. Chat's text is 28 pixels at 1920 x 1080, 19 at 1280 x 720, and 37 at
  2560 x 1440.
- On a canvas that is higher than wide the text is large for its component. Use one source for each there.

## The components

What is on the canvas is [up to you](features/world.md#components). This is where each one is by itself:

| Component | From the left | From the top | Width | Height | Pixels at 1920 x 1080 |
|---|---|---|---|---|---|
| `wires` | 0% | 0% | 100% | 100% | 1920 x 1080 |
| `chat` | 4% | 8% | 56% | 66% | 1075 x 713 |
| `persona` | 75% | 42% | 24% | 58% | 461 x 626 |
| `caption` | 8% | 76% | 66% | 18% | 1267 x 194 |
| `vote-card` | 4% | 4% | 26% | 40% | 499 x 432 |
| `job-card` | 66% | 4% | 32% | 22% | 614 x 238 |
| `work-card` | 66% | 27% | 32% | 14% | 614 x 151 |
| `question-card` | 31% | 4% | 33% | 26% | 634 x 281 |
| `hint-card` | 31% | 31% | 33% | 12% | 634 x 130 |

The effects are behind all of them and fill the canvas. Then come the wires, and then the others.

## One source for each component

To place them yourself, add one Browser Source for each, with `?area=` and its name at the end of the URL. Then drag them in OBS. For chat
it is `http://127.0.0.1:7777/?area=chat`, 1075 wide and 713 high.

What the page shows depends on what follows `area`:

| URL ends in | Shows |
|---|---|
| nothing | everything that is on |
| `/?area=chat` | only chat, over the whole Browser Source |
| `/?area=effects` | only the effects |
| `/?area` or `/?area=` | everything, as without it |
| `/?area=` and a name that is not on | nothing, but in the demo that component. The log of the Browser Source says which names there are |

Use either the source with everything or the separate ones. With both, everything is there twice, and you hear the voices twice. The
voices come from the source with everything or from `?area=persona`.

## Change the size of one component

With its own source, a component always fills that source. So its size is **Width** and **Height** of the source in OBS:

| To get | Do |
|---|---|
| the size it has on the whole canvas | Use the pixels in [the table](#the-components). On another canvas, take the percentages of its width and height |
| larger text, and everything else in it | Make **Height** larger. The text grows with it: 1.5 times the height is 1.5 times the text. Make **Width** larger by as much to keep the shape |
| more room for each line, with the same text | Make only **Width** larger |

You can also drag the corners of the source in OBS. That stretches the finished picture, so larger text gets blurry.

In the source with everything, set `x`, `y`, `width` and `height` in the table of the component in `world.toml`, in percent of the
canvas, and restart the hub. What you leave out is as in [the table](#the-components). The text keeps its size. These settings do nothing
in a source of its own, where OBS says it all.

```toml
[components.chat]
x = 4
y = 30
height = 44
```

Do not use **Custom CSS** in OBS: the
page accepts only its own styles.

## Change the look

Put this line at the top of `world.toml`, above the first `[table]`, and restart the hub:

`theme = "signal-ghost"`

| Theme | Looks like |
|---|---|
| `plain` | white text and dark cards, the default |
| `signal-ghost` | neon on near-black, like Serial Experiments Lain |
| `amber-terminal` | an old amber monitor |
| `frutiger-aero` | glass, sky and water |

`!theme amber-terminal` changes it while you are live, until the hub restarts. It changes every Browser Source at once. Chat keeps
the colours that viewers chose for themselves. To let chat choose the theme, turn on [votes](features/vote.md).

The node `theme` does this, and it is always on. It hears your command and the result of a vote.

## Settings

These go at the top of `pulse.toml`, above the first `[table]`:

| Setting | Default | Does |
|---|---|---|
| `bind` | `"127.0.0.1:7777"` | The address of the hub. Change the number after `:` if another program uses it, and also in OBS |
| `origins` | `[]` | Other addresses that the page may be opened at, like `["http://192.168.1.50:7777"]`. Only needed if OBS runs on another PC, and then `bind` must be that address too |

## If it does not work

| What you see | What to do |
|---|---|
| Nothing in OBS | Check that the hub runs, and open the URL in a browser on the same PC. An empty page is normal while nobody writes or talks |
| `cannot bind` when the hub starts | Another program uses the port, or a second hub runs. Close it, or change `bind` |
| `unknown host` in place of the page | You opened it at an address that is not in `origins` |
| One component is missing | Its table is not in `world.toml`, its feature is off, or the name after `?area=` is wrong. The hub's window names a component without its feature |
| `is now in world.toml` when the hub starts | [Move the theme and the effects](features/world.md#if-it-does-not-work) |

## Why

- **One picture on every canvas.** Sizes are in `--u`, a hundredth of the canvas height.
- **Any page can come late.** The hub's stage gives it all that is true, the theme included. The page decides only how that looks.
- **Plain ES modules**, without a bundler or a framework. A test keeps the core within 1,000 lines, and
  each file of a component, kind and effect within 200.
- **A theme** is one file that sets the properties under `:root` of `world.css` and nothing else. Its text needs a dark outline, because any
  game may be behind it. It loads nothing, and its fonts come with Windows. Chat's lines take its colour only from viewers who chose none.
- **`!theme` ends with the hub**, because `world.toml` says how a stream starts and nothing writes to it.
- **Errors only.** OBS writes nothing less to its log. If no page that plays sound is there for 30 seconds, the hub warns.
- **The demo** runs the usual nodes on `Config::demo`, which names the few tables that it keeps. So a new table stays out until somebody has
  looked whether it is safe. `demo` stands in for the parts that reach outside. Chat votes only on the weather there, because a
  new theme would replace the one that you want to judge.
