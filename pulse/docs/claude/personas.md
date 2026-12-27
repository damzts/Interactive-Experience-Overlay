# Personas

A persona is a character that you describe in a few lines, like the file that describes an agent: a name, a personality, pictures, languages and, if you like, a voice. You can have several.

**Each has its own character. The memory is shared**, so all of them know what happened yesterday, and each tells it in its own way. The limits are shared too, so a second persona costs nothing more.

## Add one

The word after the dot is its id: one word in small letters, which viewers never see. `[cast]` is for all of them together.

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
answer_letters = 60
rest_seconds = 300
```

- **`character`** goes into all that Claude writes as this persona. For several lines, use three quotes. The rules on links, insults and personal details are in `prompts.toml` and go with every
  `character`. Change them there if your personas sound too careful.
- **`avatar`** has a picture for each mood, which Claude picks, and one for `thinking`. It is on screen only while its persona works on an answer or talks.
  Of a list, another one comes each time that the persona does. A line keeps its picture to the end.
- **`answer_letters`** is how long an answer may be. Claude is told, and what is still too long is cut.
- **`rest_seconds`** begins after anything the persona says. Until it is over, no viewer gets an answer from it, and it reads no chat and says no quiet line. If others are in `who`, they take the
  turn. It never holds back an answer to you, a thank-you, a recap or a result.

## Who speaks

- **You name one:** "Shintaro, what do you think?". Without a name it is `main`.
- **Or several:** "Ene and Shintaro, what do you think?". They think at the same time, and whoever is ready first talks first. The word "and" or "y" must join the last two names. Each answer is a call of its own.
- **A viewer names one** in chat. If a message has two names, the first answers.
- **A feature has a job:** `who` in its table lists the ids that take turns. Without it, `main` does it.
- **Whoever starts something ends it**, such as a vote or a job.

They know who else is there and what was said lately. But none answers another by itself, because that would be a loop that costs money.

## How one looks

`[persona.<id>.look]` is for the picture and the captions of one persona.

```toml
[persona.shintaro.look]
comes_from = ["left", "top-right"]
color = "#ff5a5a"
caption = "bubble"
```

- **Places take turns** each time it comes on. If it talks again right away, it stays. Of two personas on screen, the second takes a free place if it has one.
- **`right` and `left`** are its place in `world.toml` and the same place mirrored. With `bottom-` it rises from below, and with `top-` it hangs head down.
- **Chat and captions step aside** for it. With a source for each component in OBS they cannot, because each is a page of its own.
- **Its voice moves it**, as loud as the clip is, and an excited one moves faster.
- **Captions follow the theme**, unless you choose another look. `color` stays, but is made lighter where it could not be read.

## Languages

What Claude writes can be in any language. What Pulse brings along is in English and Spanish, and each persona uses the first of the two in its `languages`. Cards and signs follow `main`.

## If it does not work

| What you see | What to do |
|---|---|
| ``[cast] `main` must be one of these`` | Set `main` to the id of a persona |
| `number 1 is not on stream` | An id in `who` has no `[persona.<id>]` table |
| `is called ..., and so is ...` | Two personas share a name, a nickname or a `heard_as`. Change one |
| No picture of a persona | Run `--check`. It names each picture that is not there |
