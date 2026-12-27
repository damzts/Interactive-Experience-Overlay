# Changing Pulse

## Where a new idea goes

Ask in this order:

1. Can it be a program of its own? Then it **joins with a pass**, and Pulse does not change.
2. Is it "when this is said, say that"? It is a **rule** in `pulse.toml`.
3. Is it another way to show what is known already? It is a **component**: a table with `draw`, or a folder.
4. Does the owner turn it on? It is a **feature**. What decides something in it is a node.
5. Is it there while something is true? It is a **prop**.
6. Does it happen, and pass? It is an **effect**: a file and an entry in a list.

## Where things are

| Folder | Holds |
|---|---|
| `crates/wire` | the topics and what each signal contains |
| `crates/core` | the rules of the hub. No network, and it knows no feature: to need one here is a sign that something is in the wrong place |
| `crates/settings` | reading the files of the owner, and what several features need |
| `crates/hub` | the program itself: connections, the start, `--check`, `--watch` |
| `crates/link` | what a node needs to connect, and to run other programs |
| `crates/twitch`, `crates/persona`, `crates/world`, `crates/agents` | the nodes that come with Pulse, by side. Only `agents` calls a model |
| `world` | the page in OBS, in plain JavaScript without a build step |

## Add a feature

1. Add its topics to `wire`.
2. Write the node. Keep its decisions free of network and clock, and test those. The hub makes a new node when one breaks, so what must survive is handed in or is in a file.
   If the settings decide what it may hear and say, make its pass from them and start it with `host_with`, as `rules` does.
3. Add its table, and explain each setting in the example settings.
4. To speak, send an offer. To show something, say a fact.
5. If viewers can use it, add its hint. If they see it, bring it into the demo.
6. Add it to the table in [Start](../start.md), and to the page of the part that it belongs to.

The tests name what is still missing.

## Where a value goes

| It is | It goes in |
|---|---|
| a matter of taste | `pulse.toml` |
| about what is on screen | `world.toml` |
| what Claude is told | `prompts.toml`. The code only picks the texts |
| a limit, a size, a time or a price | `system.toml`, with its range |
| a guard for keys, or for what viewers may see | the code |

An old setting that no longer exists stops the start, and the message names the line. Pulse does not read two forms of one setting.

## What Pulse will not be

These are decided. Only the owner reopens them.

- **On a stream, viewers act only through chat.** They have no page of their own, and everybody sees and hears the same.
- **OBS does the video**: capture and transitions.
- **No accounts, cloud sync, installer or database.** The only page that changes something is `/edit`, for the views, because nobody can place things by numbers.
- **Settings are read once, at the start.** Live reload makes a second copy of them, and the two disagree. Only the views and the theme of `world.toml` are read again,
  because one arranges them by looking at them.

## Check a change

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
node --test world/*.test.mjs
```

The last one also shows every component in boxes of several shapes, in Edge or Chrome. It must draw something and stay in its box. `ONLY=chat` looks at one, and `SHOTS=<folder>` keeps the pictures.

What only OBS or a live stream can show has to be looked at by hand.

## Change these docs

**The code and the config files win.** The docs explain and never repeat a default or a limit. So a changed setting needs no change here, and the tables of nodes, topics and components are written by this command:

```
BLESS=1 cargo test -p pulse-hub made_from_the_code
```

In PowerShell, run `$env:BLESS = 1` first, and `Remove-Item Env:BLESS` after it. CI fails if the tables are old.

The docs have a folder for each of the four parts: `inputs`, `rules`, `claude` and `world`. A feature is explained in the part that it belongs to, and `inside` says how the parts meet.

`docs/SUMMARY.md` is the menu. **Each page stands by itself**, so link to another only if the reader cannot go on without it. Tests limit the links and the length.
Give a measured number with its date.

To see the site, install [mdBook](https://rust-lang.github.io/mdBook/guide/installation.html) and run `mdbook serve` in the `pulse` folder. A merge into `develop` publishes it.
