# Your personas

Each `[persona.<id>]` table puts a character on your stream. You can have one or several, and all of them have the same
settings. They obey your [commands](../commands.md), and each has a caption, a picture and, if you like, a voice. A picture is
on screen only while its persona works on an answer or talks. It looks in from the edge first, steps out to talk, and then fades out.

You and your viewers call them by name. They take turns, so nobody talks over anybody, and `!shush` stops whoever is talking.

These tables alone make them say only what you type with `!say`. Other tables give them more to do:

| To make them | Add |
|---|---|
| read chat | [`[reader]`](reader.md) |
| talk when it is quiet | [`[idle]`](idle.md) |
| thank people for subs and raids | [`[events]`](events.md) |
| hear you | [`[mic]`](mic.md) |
| answer you and your viewers | [`[responder]`](responder.md) |
| recap chat, and remember earlier streams | [`[digest]`](digest.md) |
| put their heads together | [`[huddle]`](huddle.md) |

## What runs it

- `host-gate` hears chat and your mic, and turns what you ask for into a command. Everybody else's chat stays chat.
- `mouth` hears every line that a feature would like a persona to say. It picks one at a time, the most important first, and
  drops what is too old, too long or denied. Only it decides what is said.
- `presenter` hears who works on an answer and what the mouth says, and shows the caption and the picture.
- `now` hears `!now`, and tells the other features what is on stream.

All personas share these, and the [responder](responder.md) with its limits. So more personas do not cost more.

## What it needs

Nothing. A persona without a picture gets a drawn face.

## Set it up

Add a table for each persona. The word after the dot is its id: one word in small letters that you choose, and that viewers never
see.

```toml
[cast]
main = "ene"
media = "persona"

[persona.ene]
name = "Ene"
character = "a cheerful, slightly teasing companion on screen during a livestream."
avatar = { neutral = "ene/Ene_2.webp", excited = "ene/Ene_1.webp" }

[persona.shintaro]
name = "Shintaro"
character = "a bored genius who would rather be at home. You answer in few words, and you are kinder than you sound."
names = ["shin taro", "chintaro"]

[persona.konoha]
name = "Konoha"
character = "a quiet, gentle android who is always hungry and misses the obvious."
names = ["konoa", "conoha", "conoa", "con oa", "cono a"]
avatar = { neutral = "konoha/konoha_1.webp" }
```

- **You** call one by name: "Shintaro, what do you think?", or `!talk Shintaro, what do you think?`. "Shintaro, say hello"
  makes him say it. What you say without a name goes to `main`.
- **Viewers** do the same in chat. If a message has two names, the first one answers.
- **Each other**: they know who else is there and what was said in the last ten minutes, so "Konoha, is Shintaro right?"
  works.

### Who does what

Any persona can have any job. `[reader]`, `[idle]`, `[events]`, `[vote]`, `[digest]`, `[session]` and `[task]` have a
setting `who`, a list of ids:

```toml
[reader]
who = ["ene", "shintaro"]     # they take turns

[idle]
who = ["shintaro"]
```

- Without `who`, `main` does it.
- `[events]` can also have a `who` for [each kind of event](events.md#each-kind-by-itself), such as raids.
- If you say a command to somebody, that one does it: "Ene, read chat".
- Whoever starts something also ends it. The persona who announces a vote says who won, and a session or a task stays with one persona.

`[responder]` and `[huddle]` have no `who`. Whoever is called answers, and any of them may speak in a huddle.

## Settings

Under `[persona.<id>]`, for each persona:

| Setting | Default | Does |
|---|---|---|
| `name` | none, you must set it | What the persona calls itself, and what viewers and you call it |
| `character` | none, you must set it | The personality: how the replies, the recap and the huddles sound. It finishes "You are Ene, ...", and more sentences may follow |
| `languages` | `[]` | Like `["Spanish", "English"]`, best first. Empty is the language the persona is spoken to in. What it says without a model is in [English or Spanish](#the-languages) |
| `nicknames` | `[]` | More names, for you and for viewers. The mic is taught them |
| `heard_as` | `[]` | What the mic writes in place of [a name](mic.md#the-names). `names` is the old word for it and still works |
| `avatar` | `{}` | A picture in `media` for each mood: `neutral`, `happy`, `sad` and `excited`. A mood without one uses `neutral`'s |
| `voice` | the voice of `main` | A table `[persona.<id>.voice]`, see [voices](voice.md) |

Under `[cast]`, for all of them together:

| Setting | Default | Does |
|---|---|---|
| `main` | the only persona | The id of the persona who gets what you say without a name, and the jobs without a `who`. With several personas you must set it |
| `media` | none | The folder with the pictures, next to `pulse.toml` |
| `deny` | `[]` | A line with any of these is never said, answered or remembered |

### The character

`character` goes into every prompt that is written as this persona. For more than one line, use three quotes:

```toml
[persona.kaz]
name = "Kaz"
character = """
a tired old robot who has seen every game before.
You answer dryly and in few words. You hate Mondays, and you never use exclamation marks.
"""
```

Claude also picks the mood for each reply and recap, which picks the picture from `avatar`. The rules on links, insults
and personal details are built in, so nothing you write in `character` removes them. Lines from [`phrasebook.toml`](idle.md#settings) are
said as you wrote them, so change those there.

### The languages

Answers, recaps and huddles can be in any language. What Pulse says without a model is in English or Spanish:

- The lines for [quiet moments](idle.md) and [events](events.md) can be in each of the two that the persona has in `languages`.
- Everything else that a persona says is in the first of the two: "Ana says: ..." before a message, what it says about a
  [vote](vote.md), and news of [sessions](session.md) and [tasks](task.md).
- What is shown, like cards and [hints](hints.md), is in the first of the two that `main` has.

A persona with neither uses English. Three things can still be in another language. The title of what a task opened is read as
it is on GitHub. A question from chat is in the language of whoever made the recap. Claude's own words for what it is thinking
about come in English.

### A new name

With `[mic]` on, also change [`heard_as`](mic.md#the-names). Both engines are taught the new name by themselves. If you wrote out
the line of `whisper-server.ps1`, add `"-Prompt", "Hey Kaz, how are you?"` to it.

### Words they never say

An entry of `deny` is a whole word or phrase, so `"spic"` leaves "spicy" alone. A `*` at an end lets the word go on there, so
`"*word*"` also finds it inside longer words and names. Capitals do not matter, accents do. `pulse.example.toml` has a list
of slurs and threats to start from.

## If it does not work

| What you see | What to do |
|---|---|
| ``[cast] `main` must be one of these`` | Set `main` to the id of the persona who gets what you say without a name |
| ``number 1 is not on stream`` | An id in `who` has no `[persona.<id>]` table. The message lists the ids that you have |
| `use one word in small letters` | The id has a capital, a number or a space |
| `is called ..., and so is ...` | Two personas have the same name, or one of the `nicknames` or `heard_as`. Change one |
| ``avatar needs `media` `` | Set `media` under `[cast]` to the folder that the pictures are in |
| The drawn face, and not your picture | Run `--check`. It names each picture that is not there |
| `a line was dropped` in the hub's window | The reason is on the same line |
| A persona does not react when you say its name | Look for `mic heard` in the hub's window, and add that spelling to its [`heard_as`](mic.md#the-names) |

## Why

- **One set of nodes for all of them.** Two mouths would need a third part to decide who talks, and each responder would bring its own
  spend limit.
- **Two names in a message.** Only the first one answers. Two answers would cost twice and hold the mouth for longer.
- **What you ask for comes first.** A line that answers your command skips the gaps between lines and the check for a repeated line. It
  is still checked for `deny`, length, age and a full queue. The mouth knows such a line by its cause.
- **`who` takes turns and nothing else.** There are no odds and no times, so every job reads it in the same way. If you name somebody
  who is not in it, they do it.
- **A picture is there only while its persona works or talks**, so nothing can stay stuck on screen. It looks in for an answer only. A
  huddle is a surprise, and a recap is not theirs to think about.
- **The pace.** The mouth goes by the length of the clip, or by the letters without one. A clip that is late is not played.
- **Removed messages.** A line that waits is dropped. One that is being said goes on, because only `!shush` cuts a line.
- **`character` and the rules.** The character goes first in the prompt. The rules on links, insults and personal details are in the
  code and never ask for a tone.
- **`deny` and lookalikes.** Capitals, spaces and invisible characters make no difference. A letter that only looks like another one
  does, because a list of those would never be complete.
- **`!now` is forgotten at a restart.** Yesterday's game would be wrong more often than right.
- **No old forms of `pulse.toml`.** The hub names a line that it cannot read. Two forms of one setting would both need tests and docs.
