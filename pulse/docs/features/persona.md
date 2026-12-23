# Your persona

`[persona]` puts a character on your stream, called Ene unless you change it. She obeys your
[commands](../commands.md), and she has a caption and a picture. The picture is on screen only while she talks, and
then fades out.

This table alone makes her say only what you type with `!say`. Other tables give her more to do:

| To make her | Add |
|---|---|
| speak aloud | [`[voice]`](voice.md) |
| read chat | [`[reader]`](reader.md) |
| talk when it is quiet | [`[idle]`](idle.md) |
| thank people for subs and raids | [`[events]`](events.md) |
| hear you | [`[mic]`](mic.md) |
| answer you and your viewers | [`[responder]`](responder.md) |
| recap chat, and remember earlier streams | [`[digest]`](digest.md) |
| share the stream with other characters | [`[cast]`](cast.md) |

## What runs it

- `host-gate` hears chat and your mic, and turns what you ask for into a command. Everybody else's chat stays chat.
- `mouth` hears every line that a feature would like her to say. It picks one at a time, the most important first, and
  drops what is too old, too long or denied. Only it decides what she says.
- `presenter` hears what the mouth says, and shows the caption and the picture.
- `now` hears `!now`, and tells the other features what is on stream.

## What it needs

Nothing. Without a picture she gets a drawn face.

## Settings

| Setting | Default | Does |
|---|---|---|
| `name` | `"Ene"` | What she calls herself, and what viewers and you call her |
| `character` | `"a cheerful, slightly teasing companion on screen during a livestream."` | Her personality: how the replies, the recap and the scenes sound. It finishes "You are Ene, ...", and more sentences may follow |
| `languages` | `[]` | Like `["Spanish", "English"]`, best first. Empty is the language she is spoken to in |
| `media` | none | The folder with the pictures, next to `pulse.toml` |
| `avatar` | `{}` | A picture in `media` for each mood: `neutral`, `happy`, `sad` and `excited`. A mood without one uses `neutral`'s |
| `deny` | `[]` | A line with any of these is never said, answered or remembered |

### Her character

`character` goes into every prompt that is written as her. For more than one line, use three quotes:

```toml
[persona]
character = """
a tired old robot who has seen every game before.
You answer dryly and in few words. You hate Mondays, and you never use exclamation marks.
"""
```

Claude also picks her mood for each reply and recap, which picks the picture from `avatar`. Her rules on links, insults
and personal details are built in, so nothing you write in `character` removes them. Lines from `phrasebook.toml` are said
as you wrote them, so change those there.

### A new name

With `[mic]` on, also do these:

1. Change `names` under `[mic]` to spellings of the new name.
2. Add `"-Prompt", "Hey Kaz, how are you?"` to the `whisper-server.ps1` line, so that the name is written correctly.

### Words she never says

An entry of `deny` is a whole word or phrase, so `"spic"` leaves "spicy" alone. A `*` at an end lets the word go on there, so
`"*word*"` also finds it inside longer words and names. Capitals do not matter, accents do. `pulse.example.toml` has a list
of slurs and threats to start from.

## If it does not work

| What you see | What to do |
|---|---|
| `[persona] avatar needs media` | Set `media` to the folder that the pictures are in |
| The drawn face, and not your picture | Run `--check`. It names each picture that is not there |
| `a line was dropped` in the hub's window | The reason is on the same line |
