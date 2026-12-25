# All settings

The config files explain themselves, and this page shows them as they are. On GitHub, open the files instead: they are in the `pulse` folder.

Restart the hub after a change. `cargo run --release -p pulse-hub -- --check` says whether everything fits.

## pulse.toml

Which features are on, and how they behave. This is `pulse.example.toml`, which you copy to `pulse.toml`. A line that begins with `#` and has no space after
it is a setting at its default. Delete the `#` to change it.

```toml
{{#include ../../pulse.example.toml}}
```

## world.toml

What is on screen, and what can happen there. [The world](world.md) explains it.

```toml
{{#include ../../world.toml}}
```

## The effects

`world/effects.toml` is the list of effects that come with Pulse. You change one in `world.toml`.

```toml
{{#include ../../world/effects.toml}}
```

## The other two files

- `phrasebook.toml` has [the lines](idle.md) that personas say without Claude. Its first lines explain it.
- `system.toml` has limits and prices, and is on [a page of its own](system.md).
