# Personas and what they say

A persona is a character: a name, a personality, pictures, languages and, if you like, a voice. You can have several. All share the same memory and limits, so a second one costs
nothing more.

The picture is on screen only while its persona works on an answer or talks. Without one, only its
words are.

With several personas, each caption begins with the name of whoever says it. Each has a colour of its own from the theme. With many
personas the colours begin again. A chat message read aloud has a bar beside it like a quotation, and a line because it is quiet is slanted.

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
```

`character` goes into all that Claude writes as this persona. For several lines, use three quotes. Claude also picks the mood, which picks the picture. The rules on links,
insults and personal details are in `prompts.toml` and go with every `character`. Change them there if your personas sound too careful.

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
- **Captions follow the theme.** Each theme brings a look of its own, and the other looks use its letters and panels. `color` stays, but is made lighter where it could not be read.

## Who speaks

- **You name one:** "Shintaro, what do you think?". Without a name it is `main`.
- **A viewer names one** in chat. If a message has two names, the first answers.
- **A feature has a job:** `who` in its table lists the ids that take turns. Without it, `main` does it.
- **Whoever starts something ends it**, such as a vote or a job.

They know who else is there and what was said lately. But none answers another by itself, because that would be a loop that costs money.

## How much one talks

Two settings in the table of a persona, so one can be a chatterbox and another nearly silent:

```toml
[persona.shintaro]
answer_letters = 60
rest_seconds = 300
```

- **`answer_letters`** is how long an answer to you or to a viewer may be. Claude is told, and what is still too long is cut.
- **`rest_seconds`** begins after anything the persona says. Until it is over, no viewer gets an answer from it, and it reads no chat and says no quiet line. If others are in `who`,
  they take the turn. No call to Claude is made for a viewer who is passed over.

A rest never holds back an answer to you, a thank-you, a recap or a result. Rules in `[[when]]` say how often a feature acts by itself.

## Which line comes next

Only one line is said at a time. Features offer lines, and the most important one goes first:

1. news for you, and thanks
2. a recap
3. an answer, or the result of a vote
4. a chat message read aloud
5. a line because it is quiet

A line is dropped if it waited too long, repeats another, is too long, or has a word from `deny`. What you ask for skips the pauses and may repeat. Only `!shush`
cuts a line that is being said.

`deny` takes whole words and phrases, so `"spic"` leaves "spicy" alone. A `*` at an end lets the word go on: `"*word*"` also finds it inside others.

## Voices

`[persona.<id>.voice]` gives one a voice. A persona without it sounds like `main`.

| `engine` | Runs on | Setup | Good for |
|---|---|---|---|
| `"supertonic"` | the processor | `setup-voice.ps1` | every PC. Its licence asks you to say in your channel's description that the voice is machine-made |
| `"nemo"` | an NVIDIA card or the processor | `setup-nemo.ps1` | speed with a card. It can also hear you |

- **The sound comes from the page in OBS**, so it is mixed there. The caption is on time even if the clip is late, and a clip that is too late is not played.
- **Clips are kept** in `cache/voice` and used again. They can quote chat, so delete the folder if you do not want that.
- **Loudness:** no voice gets louder than it was made. Turn the loud one down with `volume`. If all are too quiet, raise the source in OBS.
- **Memory:** one program speaks for all with Supertonic, and one for all with NeMo. Only another number of `threads` starts a second Supertonic.
- **To hear the voices of Supertonic**, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples`.

Any other engine fits if a program reads a line on stdin and writes a WAV file to `{out}`. Set that program as `command`. If its model loads slowly, keep it running with
`server`. This is what a voice of Supertonic stands for:

```toml
[persona.ene.voice]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "1", "-Port", "7791"]
command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7791/"]
```

## Reading chat aloud

`[reader]` picks the newest message that is fit to say: "Vee says: ...". Links, mentions and emote names are left out. Commands, your own messages, long ones and
those with a word from `deny` are skipped. `!read` asks for it, or a rule with `if = { reader.waiting = 1 }`.
A rule gets none that is old, or whose viewer was read just now.

## Talking when it is quiet

`[idle]` says a line from `phrasebook.toml` on `!idle`. A rule with `if = { voice.quiet = true }` asks when it is quiet. No model is asked. If the persona whose turn it is has no fresh line, the next one takes it.

```toml
[[line]]
text = "It is far too dry in here."
effect = "rain"
who = ["ene"]
```

Only `text` is needed. With `effect`, the line changes the world. That is safe because you wrote it: no model may choose an effect.

## Thanking people

`[events]` reacts to subs, resubs, gifts, raids and new followers. Only one thank-you waits at a time. What happens meanwhile joins it, biggest news first, so a busy minute is a few lines.

- A follower is thanked once until the hub restarts. Many at once are thanked as a number, because follow bots have names that are made to be read aloud.
- A name with a word from `deny` is not thanked. An anonymous giver is "someone".
- Each kind can have its own table, such as `[events.raid]`, to turn it off, choose who does it, or pass over small ones.
- Lines are built in. Yours replace them only for that event, language and `who`:

```toml
[[line]]
event = "raid"
text = "¡Una raid! ¡Es {name}, con {count} personas!"
language = "Spanish"
who = ["shintaro"]
```

New followers need a login on Twitch, which [Hearing](hearing.md#new-followers) explains.

## Languages

What Claude writes can be in any language. What Pulse brings along is in English and Spanish, and each persona uses the first of the two in its `languages`. Cards and signs follow
`main`. A line of yours in a third language needs `who` and no `language`.

## If it does not work

| What you see | What to do |
|---|---|
| ``[cast] `main` must be one of these`` | Set `main` to the id of a persona |
| `number 1 is not on stream` | An id in `who` has no `[persona.<id>]` table |
| `is called ..., and so is ...` | Two personas share a name, a nickname or a `heard_as`. Change one |
| No picture of a persona | Run `--check`. It names each picture that is not there |
| `a line was dropped`, `a line was not voiced` | The reason is on the same line |
| `nobody can hear her` | Turn on the source with everything in OBS, or the one with `?area=persona` |
| `run setup-voice.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Run it |
| `has no line that it may say` | Every line of the phrasebook is for somebody else or in another language. Add one |
| `the table [events] is gone from this file` | Your phrasebook is from an older Pulse. The message has the lines to put in its place |
