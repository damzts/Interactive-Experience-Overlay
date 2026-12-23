# More than one character

Each `[cast.<name>]` table adds a character who shares the stream with Ene. You and your viewers call them by name. They
take turns, so nobody talks over anybody, and `!shush` stops whoever is talking.

Ene still does the recaps, the reading, the idle lines and the thanks.

## What runs it

No node of its own. The guests share Ene's [mouth](persona.md#what-runs-it) and the [responder](responder.md), with its
limits, so more characters do not cost more. `deny` and the built-in rules hold for all of them.

## What it needs

[`[persona]`](persona.md). To answer, they need [`[responder]`](responder.md). Without it they only say what you tell them to.

## Set it up

Add a table for each one. The word after the dot is for you, and never shown:

```toml
[cast.shintaro]
name = "Shintaro"
character = "a bored genius who would rather be at home. You answer in few words, and you are kinder than you sound."
names = ["shin taro", "chintaro"]     # other spellings that your mic's recognizer writes
avatar = { neutral = "shintaro/Shintaro_2.webp" }
```

- **You** call one by name: "Shintaro, what do you think?", or `!talk Shintaro, what do you think?`. "Shintaro, say hello"
  makes him say it. While you hold the key, a line without a name is for Ene.
- **Viewers** do the same in chat. If a message has two names, the first one answers.
- **Each other**: they know who else is there and what was said in the last ten minutes, so "Konoha, is Shintaro right?"
  works. With [`[banter]`](banter.md) they also talk among themselves.

## Settings

| Setting | Default | Does |
|---|---|---|
| `name` | none, you must set it | What the character is called |
| `character` | none, you must set it | As `character` under [`[persona]`](persona.md#her-character) |
| `languages` | `[]` | As under `[persona]` |
| `names` | `[]` | Other spellings of the name that your mic's recognizer writes |
| `avatar` | `{}` | A picture for each mood, in the `media` folder of `[persona]`. Without one the character gets a drawn face |
| `voice` | Ene's voice | A `[cast.<name>.voice]` table with a `command`, and a `server` if it needs one, as under [`[voice]`](voice.md) |

With `neural-voice.ps1`, give each character its own `server` with another `-Port`, and use that port in `command`. Each one
loads the voice again, so watch your memory. `pulse.example.toml` has the lines to copy.

## If it does not work

| What you see | What to do |
|---|---|
| `use one word in small letters` | The word after the dot has a capital, a number or a space, or is `main` |
| `is called ..., and so is ...` | Two characters have the same name, or one of the `names`. Change one |
| He does not react when you say his name | Look for `mic heard` in the hub's window, and add that spelling to his `names` |
