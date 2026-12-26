# Effects, votes and hints

This is where viewers touch the world. All of it goes through chat.

## Effects

An effect crosses the whole picture once and ends by itself. Rain, wind and static are long. A spark for a follower, lanterns for a sub or gift, and fireworks for a raid are short.

The rest heeds the weather. In the wind chat leans and the line sways, and in the rain it drips.

You, a vote, an event, a viewer, a rule, a program, or a line of your phrasebook can ask for one. One place decides whether it happens:

- Only one long effect at a time. Short ones pass over it.
- After its end, the same one rests for a while.
- One that does not fit is dropped. What chat chose in a vote always happens.
- A new cause adds to a short one that is on, and its time begins again, up to a limit.

A short one is as big as its cause: a lantern for each gift, more rockets for a bigger raid. An event that you turned off in `[events]` still brings its effect.

### Who may bring one

`by` in `world.toml` says so, and replaces the whole list. `least` holds back small raids and gifts, and nothing else:

```toml
viewers_rest_seconds = 120    # above the first [table]

[effects.rain]
by = ["vote", "host", "viewer"]

[effects.fireworks]
least = 5
```

- **`"viewer"`** lets anybody in chat type `!effect rain`. All viewers share one rest, and they never end one that is on or add to it. Anybody else can end a long one of theirs. No effect is open to viewers until you do this.
- **`"program"`** lets a program or a rule of yours bring it. A program says `world.ask` with `{ effect: "rain" }`, and `size` if it likes. Its pass has to allow that topic.

## Votes

`[vote]` lets chat choose the weather, which is one of the effects, or the theme. A viewer types `!1` or `!2` and nothing else. Each counts once, and the last
vote stands. With too few voters nothing changes. A tie is drawn by lot.

`!vote` opens one at once. One of a rule opens after a while, and `[hints]` announces it. The weather lasts a few minutes. A theme stays until the next vote or your `!theme`.

If the hub says `no vote started`, one is open or announced already, or you asked for something that is not in `about`.

## Hints

`[hints]` shows a card with a thing that viewers can do, such as calling a persona by name, on `!hint` or by a rule. There is a hint only for what is on. They
make room for the card of a job, and rest for a while if the thing just failed.
