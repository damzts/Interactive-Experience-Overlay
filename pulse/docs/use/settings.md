# All settings

These are the files themselves. Restart the hub after a change, and run `--check` to see whether everything fits.
On GitHub, open the files instead: they are in the `pulse` folder.

| File | Says |
|---|---|
| `pulse.toml` | which features are on, how they behave, your programs and your rules. It holds your keys and is not committed |
| `world.toml` | what is on screen |
| `phrasebook.toml` | the lines that personas say without Claude. Its first lines explain it |
| `system.toml` | limits and prices. You rarely need it |

## pulse.toml

This is `pulse.example.toml`. A line that begins with `#` and has no space after it is a setting at its default. Delete the `#` to change it.

```toml
{{#include ../../pulse.example.toml}}
```

## world.toml

```toml
{{#include ../../world.toml}}
```

## The effects

`world/effects.toml` is the list that comes with Pulse. You change one in `world.toml`.

```toml
{{#include ../../world/effects.toml}}
```

## system.toml

If a price of Claude changes, correct it here. Your limits are counted with these prices, so with one that is too low you pay more than your limit.

`git checkout system.toml` brings back the values that came with Pulse. If `git pull` stops at this file, note your values, run that command, pull,
and put them in again.

```toml
{{#include ../../system.toml}}
```
