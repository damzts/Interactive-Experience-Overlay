# Changing Pulse

## Where things are

| Folder | Holds |
|---|---|
| `crates/wire` | the topics and what each signal contains |
| `crates/core` | the rules of the hub, and reading the settings. No network |
| `crates/hub` | the program itself: connections, the start, `--check` |
| `crates/link` | what a node needs to connect, and to run other programs |
| `crates/twitch`, `crates/persona`, `crates/world`, `crates/agents` | the nodes, by side: Twitch, speaking, the screen, and Claude |
| `world` | the page in OBS |
| `docs` | this site |
| `skills` | how Claude's agents work on this repository |

Only `agents` calls a model. `wire` and `core` have no network, so they are quick to test.

## Check a change

Run these from the `pulse` folder. They also run on each pull request.

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
node --test world/*.test.mjs
```

What only OBS or a live stream can show, such as a new picture, has to be looked at by hand. The demo helps with that.

## Add a feature

1. **Signals.** Add its topics and what they contain to `wire`.
2. **The node.** Put its decisions in a part without network or clock, and test that. The hub makes a new node when one breaks, so what must survive that is
   handed in from outside or is in a file.
3. **Its table.** Add the settings, what the feature needs, and where it starts.
4. **Speaking.** Send an offer to [the mouth](speaking.md#the-mouth). If it speaks as somebody, give it a `who`.
5. **Showing.** Say a [fact](world.md#facts-and-components), and add it to a component.
6. **Viewers.** If they can use it, add its hint. If they see it, bring it into the demo.
7. **Docs.** Add a page to the user part, and a paragraph to the page here that it belongs to. Settings are explained in the example
   settings and nowhere else.

Then run the tests. They name what is still missing, such as a line in the example settings or a page.

A new **component** is a folder. A new **effect** is one file and an entry in the list of effects. A new **theme** is one file. None of them
needs a change in Rust.

## Where a value goes

| It is | It goes in |
|---|---|
| a matter of taste | `pulse.toml`. The default is what most streams want |
| about what is on screen | `world.toml` |
| a limit, a size, a time or a price | `system.toml`, with its range |
| a result of other values | the code, where it is calculated from them |
| a guard for keys, or for what viewers may see | the code, as a constant |

If `system.toml` is missing, or a value in it, Pulse uses the copy that it was built with. Some values can only be raised, because less than what Pulse comes
with was never tried.

If an old setting no longer exists, the hub does not start and names the line. It does not read two forms of one setting, because both would need tests and docs.

## Change these docs

The pages are plain Markdown in `docs`. They read the same on GitHub and on the site.

**The code and the config files win.** The docs explain ideas, and never repeat a value. So most changes need no change here:

| You change | Update |
|---|---|
| a setting or its default | the code, and the config file with its comment. A test compares them, and the site shows the file |
| a limit in `system.toml` | nothing else |
| a node, a topic, or where a component is | nothing by hand. Run the command below |
| how something works or why | its page |

```
BLESS=1 cargo test -p pulse-hub made_from_the_code
```

In PowerShell, run `$env:BLESS = 1` first, and `Remove-Item Env:BLESS` after it. This writes the tables that are made from the code. CI fails if they
are old. What a node is comes from the first sentence of its file.

- **`docs/user`** says what something does and how to use it. **`docs/developer`** says how it works and why.
- **`docs/SUMMARY.md`** is the menu, and the only place with an order. A new page must be in it.
- Each feature has a page of its own. If two features need to share one, the split between them is wrong.
- **Describe ideas and not code.** Name a file only if the reader has to open or change it. Do not write a limit or a default.
- Give a measured number with its date, and say so if something was not measured.

To see the site while you write, install [mdBook](https://rust-lang.github.io/mdBook/guide/installation.html), run `mdbook serve` in the `pulse` folder,
and open the address that it prints. A merge into `develop` publishes it.
