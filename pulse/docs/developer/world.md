# The world: what is on screen

The page in OBS is a transparent canvas. It shows what is true and decides nothing. The nodes decide, and never say how anything looks.

```
 a node:       "a vote is open: rain 9, wind 5"
                        │
 the stage:    keeps it for as long as it is true
                        │
 the page:     wires → signs with birds      vote card → rows in a card
```

## Facts and components

A **fact** is a state, and never a story of how it came to be. A vote is its question and counts, not each vote that came in. So a page that
opens late still shows all of it.

A **component** reads facts and draws them its own way. You turn each one on in `world.toml`.

- Two components may show the same fact. Then you see it twice. If none does, nothing is shown and nothing breaks.
- No component knows another, so any of them can be on alone.
- A node never says how something looks, where it is, or what lies over it. A test refuses such words in facts.
- A new look needs only a new folder with a component. Yours go in `my-world` and are treated like those of Pulse. See
  [your own components](../user/world.md#your-own-components-effects-and-themes).

**Whatever moves has a cause and an end.** Chance decides only small things, such as where a bird sits. When nothing happens, the page draws
no new frame, so it takes no power from your game. Large parts change less than three times a second, because faster flashes can harm viewers.

## The page

- **The size is the size of the source in OBS.** Everything is measured in percent of the canvas, and text by its height. So one picture fits every
  canvas.
- **It only listens.** It says nothing to the hub, and no node waits for it. Any number of pages can be open, and small drawing details, such as
  which bird hops, may differ between them.
- **Plain JavaScript**, without a build step or a framework. A test keeps it small.
- **A theme** sets colours and fonts and nothing else. Text needs a dark outline, because any game may be behind it. Pictures, sounds and fonts never
  load from the internet.
- **`!theme` ends with the hub**, because `world.toml` says how a stream starts, and Pulse never writes to your settings.

## The wires

The telephone line is one component that shows nearly everything: chat as birds, votes as signs, news as cards that hang from the line, and jobs as
tags on the pole.

- What came later hangs below what is in its way. A chat line under a card is hidden and not moved, because moved lines would jump.
- Birds move one after another, and a full line lets the oldest hop. Otherwise a busy chat would be only flicker.
- The birds come from a count of messages. The page never learns who wrote or what. So when a vote comes in, the newest bird flies to the sign, and
  that is mostly the voter's.
- That a job's card is packed and leaves as a parcel is only drawing. The hub knows just the state of the job.

## Chat lines

A node keeps the few newest lines on the stage and limits how many are new in a second, because faster changing lines cannot be read. In a
raid, older ones are never drawn. Bots that you ignore are still shown, because you want to see in OBS what is in chat. They bring no bird, because birds
show that viewers are there.

## Effects

Effects belong to the whole canvas. They know no component, and no component reacts to them.

Many things can ask for one: you, a vote, a viewer, a raid, a line of a persona. All of them say the same, "please, rain". **One node decides**
whether it happens. So the rules are in one place:

- Only one long effect at a time. Short ones, such as fireworks, pass over it.
- After its end an effect rests for a while.
- One that does not fit is dropped and not kept, because it would come minutes after its cause.
- What chat chose in a vote always happens. You can end what a viewer brought.
- Viewers share one rest. One for each viewer would need a memory of single viewers, and many accounts would get around it.

What triggers an effect and what an effect looks like never know each other. So a new effect is one entry in a list and one file.

## Votes

A vote counts only `!1`, `!2` and so on, because a bare number is ordinary chat. Each viewer counts once, and the last vote stands.

- No words of a viewer reach the signs or a persona. Who voted for what is forgotten when the vote closes.
- A tie is drawn by lot. Otherwise the first answer would win too often.
- A vote that opens by itself is announced before, and only if enough people will still be there. So the announcement comes true.

## Hints

A hint tells viewers something they can do. Each feature that viewers can use adds its own hints, so there is never one for a feature that is off.
What just failed is not advertised for a while. Nobody says hints aloud, because they would hold the mouth. There are none about subs, because
asking for money is yours to decide.

## The window for a question

While a persona works on a viewer's question, a window shows it. The project before Pulse had a whole desktop of windows, and that is the part that went
wrong. So the rules here are strict:

- A window opens because of something that happens, and stays for as long as that lasts. It also has a time limit, in case the real end was missed.
- It is a frame with text and not an app. There is one at a time.
- If a moderator removes the question, the window goes blank before it closes, so that nobody reads it during the movement.

It is a feature of its own, because it puts viewers' words over your game in a new place.

## What Claude does

`[backstage]` counts calls, tokens and cost since the start of the hub. It is a view for your audience and no bill, so it keeps nothing. It hears that a
call began, what it is about in a few words, and what it used. It never gets a prompt, an answer or a name.

Only answers and recaps say when they begin. Huddles and sessions tell only what they used at the end, so the lamp stays dark for them.
