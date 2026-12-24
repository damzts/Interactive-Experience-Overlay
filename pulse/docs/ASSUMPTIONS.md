# Assumptions

One line each: question, choice, why.

- What line width? `max_width = 120` in `rustfmt.toml`, so the scaffold passed its own format gate.
- `insta` snapshots or shared fixtures for golden frames? `fixtures/frames.json`, because Rust and the page read the same file.
- Is the world pass injected into the page or fetched? Fetched before each join, so a restarted hub needs no page reload.
- Do persona topics carry an id, and must a reserved topic have a sayer? No id, and at most one sayer.
- What kind is the host's `!say`? `attention` with no rate limit, because what the host asked for comes first.
- Is the avatar always visible? No, only while a line is up, so nothing can stay stuck on screen.
- Should the chat wall hide `!commands`? As the owner likes, with `commands` under `[chat]`. It hides those of other bots too, like
  `!discord`, because to a viewer they are the same. "!!!" is no command.
- Is an ignored account hidden from the chat wall? No, the owner sees in OBS what is in chat. But it brings no bird, because the
  birds are how a viewer sees that chat is alive.
- Does an ignored account that raids bring a flock? No. Whoever is on the list gets no attention for anything.
- Which node says idle lines? A new `idle` node, so the phrasebook stays out of the mouth.
- Does `!read` read the host's own messages? No, only viewers'.
- Is reading chat unasked on by default? Yes (`read_every = 1`), because the owner asked not to have to drive it.
- Does `--check` try the voice or the mic? No, it only looks for the program, its script and what our own scripts load.
- Which voice? Windows speech (Zira) through `voice.ps1`, because it needs no download. `command` of a persona's voice swaps it.
- Which natural voice? Supertonic 3, on the processor. Kokoro took 7 s for a line, Piper has no voice that speaks both
  languages, and the larger models (Qwen3-TTS, Chatterbox) need Python and memory on the game's graphics card.
- Which page is heard? The one inside OBS, or one opened with `?audio`, so no second pass role or URL change is needed.
- Are old clips deleted? Yes. When the hub starts and `cache/voice` holds more than 200 MB, the oldest go, some hundreds of
  lines are kept, and a deleted line is made again in half a second. There is no setting. Files with other names stay.
- Which model answers and writes the digest? `claude-haiku-5-5` by default (owner's choice), because somebody waits for it or it
  is simple. `model` under `[digest]` or `[responder]` picks another one.
- World, is it on by default? Yes in the example, because it is meant to be seen.
- World, what does a message do when 12 birds sit on the line? The one that has sat longest hops and stays. If it left for a new
  one, a busy chat would be nothing but birds that come and go.
- World, does each message of a raid move a bird? No, one in 200 ms, because more than that is only flicker.
- World, what happens to an effect that is asked for during another? It is dropped. If it waited, it would come minutes
  after its cause. Only what a vote chose ends the other and needs no rest, because viewers were told that it won.
- World, does the page read `world/effects.toml`? No. The name in the prop finds the file, so the page has no list to keep.
- World, which effects are long? Those of 30 seconds or more. The length says it, so the list needs no setting for it.
- World, why are the effects of follows, subs and raids short? A short one passes over a weather that chat chose, so neither is lost.
- World, what if ten people follow at once? One spark. It rests for two seconds, and more would only flicker.
- World, does the size of a raid matter? For its flock, up to 24 birds, and for the fireworks if the owner sets `least`. Those that
  come are the same for all, and the line that thanks for it has the name and the number.
- World, does `least` also hold back the birds of a small raid? No. They are as many as came, so a raid of one is one bird.
- World, how short or long may the owner make an effect? From 3 seconds, the time to cross the picture and leave, to an hour, because
  the host cannot end one.
- World, may a model choose an effect? Not yet, the owner decides. What it reads has words of chat in it, even when it answers the host.
- World, how long do viewers wait? Two minutes for all of them together, after the effect ends. One rest for each viewer would need a
  memory of single viewers, and many accounts would pass it.
- World, may the host end what a viewer brought? Yes, by bringing another long effect. Otherwise one viewer could keep the host from
  the weather for three minutes.
- World, why is `herald` a node of its own? It says `world.ask` like every other trigger, and `world-keeper` needs no event and no name.
- Votes, does the bird of an old vote move when its viewer votes again? No. Each message has a bird of its own, and the number is right.
- Votes, why does the same vote again not send a bird? A sign full of birds with a count of 1 would mislead.
- World, why does `host.cmd` also carry an effect? The persona's nodes learn from it that the host spoke to the hub, and not to them.
- World, why is a chat line hidden under a card, and not moved? Moved lines would jump each time that a card comes or goes.
- World, why does the node not say where a bird sits? Only the page knows how long the line is and how it hangs.
- Is the spend cap per month? No, for the last 24 hours, in a small file in `cache/`. A monthly limit
  belongs on the API workspace in the Claude Console.
- `max_usd_per_day` under `[claude]`, how does a session count? With all that it may use, from its start until it ends, and then with
  what it cost. Else answers could spend the money that the API already lets the session use.
- Is there a default for it? No. The limits of each feature hold already, and one for all would silence somebody who set nothing.
- What if a file with spending is damaged? Its whole limit counts as used for 24 hours, because nobody knows what was
  spent. The hub starts and names the file to delete. A missing file is a first start, so nothing was spent.
- Are viewer names sent to the model? No, only message text.
- When does a recap happen by itself? Every 10 minutes, if at least 8 new fit messages arrived.
- Where does the key come from? Only `pulse.toml`. An `ANTHROPIC_API_KEY` in the environment is ignored,
  so nothing is billed without a choice made for Pulse.
- Which messages does `responder` answer? Only ones that say her name. Asking the model about every message
  would cost far more.
- Is `responder` on by default? No. It can spend much more than the recap, so turning it on is a choice.
- Does it remember the conversation? Yes, the last 6 exchanges of the last 10 minutes, at most 2,000 bytes.
- Memory, may a viewer's exchange be seen when she answers somebody else? Yes, by other viewers and the host. It was
  public already, in chat and in her voice, and there is one persona with one shared view. It carries no name.
- Memory, may a viewer's answer draw on the host's words? No, only on what she answered aloud, because
  `captions = false` hides what the host said.
- Memory, is a line that `!shush` cut remembered? Yes, because she had begun to say it. One that was dropped is not.
- Is the mic muted while she speaks, as the plan says? No. You talk to her whenever you hold the key, and
  muting would drop what you said while she was reading chat. Use headphones so she is not heard back.
- With an open mic, what is meant for her? Only lines that start or end with her name. Each answer costs money,
  and "say" is an ordinary word.
- Which key opens and closes the mic? F10, next to F9. It beeps, because the overlay does not show the state.
- Are captions word by word? Nearly. The phrase so far is transcribed again and again, so a word can change
  until the pause. The model stays loaded in a server, on the processor, to leave the graphics card to the game.
- A sentence that is cut at a breath, when does she act? After a pause of 0.7 s, on all of it. If a part after a breath
  starts with a name, the command starts there.
- The mic is closed halfway through a cut sentence, does the first half count? No, half a session is worse than none.
- Spanish commands, is "cállate" inside a longer sentence one? No. As in English, only the whole line is.
- Why "clear chat" and not "clear"? Longer phrases are harder to hear by mistake.
- Can free talk be typed? Yes, `!talk how are you` in chat does the same as saying it.
- Which key? F9. Change it in `[mic] record`.
- What does `[mic]` run without settings? `listen.ps1` and `transcribe.ps1`, because they need no download. Whisper is not
  used by itself when it is installed, because then `[mic]` would mean something else after a setup script.
- Why two programs? So that changing the recognizer does not mean rewriting push-to-talk and recording.
  A transcriber that loads a large model loads it again at each press.
- Which Whisper setup? CPU build, so it does not compete with a game for the graphics card, the
  multilingual `base` model, and a voice detector. Without the detector it wrote words for noise.
- Sessions, where do they run? Anthropic's cloud (owner's choice), with their API key and a cap of 5 USD each.
- M9, is a separate doorman needed? No. An agent never asks, so nothing waits for the host's attention.
- M9, may the agent read issues? No. The repository is public, so issues are strangers' text. Pulse hands over the text of one
  that the owner names and wrote.
- Issues, what if only a helper with write access edited the owner's issue? It is refused, also if the owner edited it later. The
  helper's words may still be in it, and nobody reads it first with `confirm = false`.
- Issues, why is a long one refused and not cut? The part that is cut off could be what must not be done.
- Issues, what if the words name an issue only in passing, as in "fix what issue 88 broke"? It counts as named. If it is a
  stranger's, she refuses, and the host says it again without the number.
- Issues, does a closed one count? Yes. Only the owner and those with write access can close it, and she says its title.
- Refactor, are keys split into their own file? No. The owner pastes them in `pulse.toml`.
- Refactor, may [github] have an empty token? Yes. `!session` and `!task` then say what is missing, and the hub runs.
- Refactor, where does a prop without an area go? `sky`, so a node that names none still shows.
- Refactor, is `look.css` built? No. `?area=` moves things, and themes change the colours.
- Themes, does `!theme` last after a restart? No. `pulse.toml` says how a stream starts, and nothing writes to it.
- Themes, do chat lines take the theme's colour? Only from viewers who picked none on Twitch.
- Themes, is there a switch to turn them off? No. The node always runs and starts with `plain`, which looks as before.
- Sessions, why is "session" alone no command, as "encargo" is? It is an ordinary word on a stream. So it takes the name of
  an agent after it, or "new session". "Encargo" stays, because it is seldom said by chance.
- Sessions, who chooses the agent? The host by name, or else Haiku by the descriptions, before the code. It costs well under a cent.
- Sessions and tasks, why two features? One that hid where it ran made both harder (owner's choice). The words of the host
  choose. A task never moves to the key when the plan's limit is reached. Usage credits of the plan can still pay for it, and
  only claude.ai can turn those off.
- Tasks, do they have agents? No. A routine has one saved prompt and one model, so an agent was only words added to it. What the
  host says goes to Claude word for word, so `instructions` can hold any roles, and nothing has to be chosen with a paid call.
- Sessions and tasks, what does `!cancel` alone stop? Both. Something that goes on by mistake is worse than one more start.
- Sessions and tasks, what if both wait for a code? Each takes only its own. They share the list of codes, so that a code for
  one is no wrong try for the other.
- Tasks, why a routine? `claude --cloud` starts sessions only from a terminal with a person at it, and
  running Claude on the host's PC would let a task see it.
- Tasks, how long may one take? Two hours, because nothing says that it failed.
- Sessions, does the card show the cost? Only with `[backstage]`. The personas always know it (owner's choice), so a viewer who
  asks may hear it.
- Sessions and tasks, is the report shown? Yes, all of it (owner's choice), up to 3,000 characters, which take two and a half
  minutes to scroll by. `full_report = false` turns it off.
- Sessions and tasks, what counts as sensitive in it? What a pattern in `private.rs` finds, and `deny`. A model could judge better, but it
  is one more paid call that can also be wrong. When in doubt it hides, so the rest of a line after "token:" is lost too.
- Sessions, what is a day? The last 24 hours, so no time zone is needed. The default limit is 10 USD.
- Sessions, may several agents work on one? No. One agent, one session at a time.
- Backstage, may viewers see money? Yes, if the owner adds `[backstage]`, because they asked for usage on stream.
  Without the table it stays in the hub's window.
- Backstage, does it need `[persona]` or a key? No. Alone it shows nothing and does no harm.
- Backstage, from when does it count? The start of the hub, in memory. It is about this stream, not a bill.
- Persona, when does she look in? Only while `responder` makes an answer, to the host or a viewer. A scene is a surprise, and a recap
  and a session are not hers to think about.
- Persona, what if she thinks about one answer while she says another? She talks, and looks in again after the line.
- Backstage, what is the end of the dial? 10 dollars, and the start one cent, by powers of ten. The limits belong to other features,
  and one session can cost more than a whole evening of replies.
- Backstage, is the lamp lit while a session is away? No, only while a call of Pulse runs. The session has its tag.
- Backstage, is a session with `on_stream = false` counted? Yes. The totals say nothing about the job.
- Backstage, and when a session and a task are both on the board? Their cards have two lines each, and thinking cards are hidden.
- Backstage, what does a tiny or unknown cost look like? `under $0.01`, or no dollars at all for zero. `$0.00` would say it was free.
- Backstage, how are tokens shortened? Cut to one decimal, never rounded up, so `999,999` is `999.9k`.
- Backstage, which cards give way on a full board? Thinking cards share a row and show two lines, because a session stays longer.
- Twitch, does its node look for news on a timer, like `host-mic`? No, it waits for them. Windows wakes a program only every
  15.6 ms, so a timer of 10 ms made each message 9 to 13 ms later, and up to 26.
- Raids, how many lines a second does the wall draw? 15, because eight lines that change faster cannot be read.
- Votes, how does a viewer vote? `!1`, alone in the message. A bare `1` is ordinary chat, and she never reads a line with `!` aloud.
- Votes, when is chat active? When `min_voters` different people wrote in the last five minutes, the host included, and
  bots that are not under `ignore`.
- Votes, what about a tie? By lot, because giving it to the first answer would favour the same one each time.
- Votes, which kind of line announces one? `reply`. A `read` would nearly always lose to the chat reader's own lines.
- Votes, are names or votes kept? Only in memory until the vote closes.
- Events, which ones? Subs, resubs, gift subs and raids, and follows with a login. Channel points are not used.
- Follows, why must the login be the channel's own account? A moderator's would do for Twitch. But the code may be seen on
  stream, and then a viewer could approve it.
- Follows, why does an unanswered login print a new code every 30 minutes? The old one is no longer good, and the owner may
  look at the window at any time.
- Follows, why is a crowd not greeted by name? The names of follow bots are often made to be read aloud.
- Events, who is thanked when an anonymous viewer gives? "someone". A name that is on the `deny` list is not thanked at all.
- Events, is a viewer's resub message read aloud? No, it is left out of the signal until something needs it.
- Events, what is a gift bomb below `least`? Nobody mentions it. The hub does not hear of its single gifts, so they are not
  thanked for either.
- Phrasebook, may a persona with two languages mix them? Yes, from line to line, and never within one. What is added to a line for
  a second event is in the language of the first.
- Phrasebook, is `who` checked against who is on stream? No, because the file that comes with Pulse has lines for three personas.
  `--check` names the ids that nobody has.
- Phrasebook, can "someone" be changed, the word for an anonymous giver? Not any more. It has to fit the language of the line.
- Votes, are the names of the themes translated? No, because `!theme` takes only the real ones.
- Restart, is a node that keeps failing given up? No. It is tried every 30 seconds, because a stream lasts for hours and the
  cause may pass. The hub's window says why each time.
- Restart, does the new node get the signals it missed? No. One of them may be what broke the old one, and a read-out of old
  chat is worse than a gap. The recording goes on in the same file, with that gap.
- Restart, what does a session cost that was cut off while starting? Its whole limit, because its session may be running.
- Restart, is a node that hangs replaced? Only if it hears enough to lag. Rust cannot stop code that does not return.
- How long can a signal be answered? For 131,072 signals, which is two minutes at 1,000 a second and hours on a normal
  stream. That covers two 60-second model calls, one waiting for the other, and takes 2 MB.
- Does any node outside the hub hear signals? Only the `tail` example today. So `node::remote` does no more than join again
  and resume, and it keeps no position on disk: a program that is started again begins from now.
- Persona, does an older `pulse.toml` keep working? No. The hub stops and names a line that it cannot read. Two shapes for one
  thing would both need tests and docs for ever.
- Persona, how does the owner's text join the prompt? It finishes "You are <name>, ...", so the defaults give the same
  words as before. The recap now has her character too.
- Persona, may a built-in rule ask for a tone? No. The recap asked for "friendly" sentences, against a character who is not.
- Persona, what does an empty `character` do? It stops the hub. Before, she was told "You are Ene, ."
- Persona, does `languages` set the recognizer's language? No. `-Language` belongs to the program in `[mic] server`.
- Now, why a node of its own? So that one place cleans the text, keeps it to 100 characters and confirms it, whichever
  agents are on.
- Now, does it survive a restart? No. A game from yesterday would be wrong more often than right.
- Questions, is it on by default? Yes, with `[digest]`. The questions are already paid for, and it calls no model.
- Questions, what counts as an answer? Anything the host says or types in the 45 s after a question, except an order to
  her. She only learns that the host spoke, so talk about something else is credited too.
- Questions, when is it quiet? 8 s after the host and 4 s after her. Without `[mic]` she cannot tell that the host is
  talking and only goes by herself and by what the host types.
- Questions, which kind? `thought` for the question, which never waits in line, and `attention` for the credit, which is
  worth nothing if it comes late.
- Removed chat, is a line cut that she is already saying? No. Only `!shush` cuts a line, and the caption would flash.
- Removed chat, does a recap that is made or being made change? No. It holds no message. Its questions do go.
- The log, does it keep chat? No, and nothing the host said. A viewer's message has only its number on the bus.
- The log, how many are kept? This run and the one before.
- Cast, a set of nodes for each persona, or one set for all? One set. Two mouths would need a third part to decide who
  talks, and each responder would bring its own spend cap.
- Cast, who answers a message with two names? The first one named. Two answers would cost twice and hold the mouth for longer.
- Cast, does each persona get the gaps of `[responder]`? No, they share them. A viewer who asked Ene waits for Shintaro as well.
- Cast, is there an "everybody" to call? Not yet. A line without a name goes to `main`.
- Cast, may a viewer make a persona say something? Only through the model. `say` is the host's.
- Cast, who has a job without a `who`? `main`, so that a small file needs no `who` at all.
- Cast, may `who` hold more than a list, like odds or times? No. A list that takes turns is easy to foresee, and every job reads it
  the same way.
- Cast, what if the host names somebody who is not in `who`? They do it. What the host asks for now goes before the file.
- Cast, what does a wrong id in `who` do? It stops the hub, which says which one it is by its place in the list. It never quotes it.
- Mic, why `needs_name` and not "no names"? Whether an open mic needs a name depended on whether `names` was empty, and that says
  nothing once each persona has its own. A held key never needs one.
- Huddle, why one call for all of it, and not one for each line? It costs a quarter, the lines fit together, and it has an end.
- Huddle, why a kind of its own? `thought` needs 20 seconds between lines, and a huddle would block the idle lines.
- Huddle, does it go on after an interruption? Only what it ends in, because that makes sense to somebody who heard nothing else.
- Huddle, what of one that comes too soon after another? It is left out. Its notes are there for the next one.
- Huddle, may it build on an earlier idea? No. An idea is no fact, and ideas about ideas drift away from what happened.
- Huddle, when is an idea a repetition? When three fifths of the words that tell something are the same, one way or the other. An idea
  that reuses the words of an old one for something else is lost too.
- Huddle, may a line have a number that no note has? No, except in an idea, like "for 5 minutes". Other made-up facts cannot be seen.
- Huddle, does a vote that nobody won start one? No. There is nothing to talk about.
- Huddle, is one unfit line dropped alone? No. Each answers the one before, so it is all of them or none.
- Ideas, which one is "that one"? The newest of today. She says it before anything starts, so the host hears if it is the wrong one.
- Ideas, when are words a persona's? When three fifths of them are in an idea, or in one of the last 50 lines and the mic heard them.
  The host's own words may look like that by chance. Then a code is asked for, which costs a moment, and the other way costs money.
- Ideas, does "yes" after "Shall I hand that over?" start it? No, "yes" is talk. "Do that one" is not said by accident.
- Ideas, is an idea kept off the stream with `on_stream = false`? No, viewers heard it in the huddle. The card and the result are.
- Bets, what can they be about? Five things that Pulse sees as numbers or as the end of a job. A bet on the game or on a boss would
  need a model to say who won.
- Bets, who writes the line? Pulse, from the numbers, so nobody can hear one bet while another one is checked.
- Bets, can viewers decide one by writing a lot? Yes, and that is half the fun. Nothing is won but a word.
- Bets, does one survive a restart? No. Nobody counted meanwhile.
- Fading, how long? 1.5 seconds. A line is at least 2, so a picture is gone before the one after the next comes.
- Deny, is a letter that only looks like another one the same? No. Only what nobody can see is ignored. A list of lookalikes
  would never be complete, and the host can add a spelling.
- Programs, does a server start again with the recorder? No. Without a mic the recorder is tried every 30 seconds for as long
  as it takes, and loading a model each time would take the processor from the game.
- Programs, is a server that hangs replaced? That of a voice, after three lines in a row without a clip. One slow line is no hang.
  That of `[mic]` only if it ends. Each line or recording gives up on it in time.
- Programs, does a clip from the cache count as an answer? No, and it is no miss either. It proves nothing about
  the server.
- Programs, what if a voice is only loading? Lines from its first 30 seconds do not count. On 2026-12-23 the natural voice was
  ready in 1.5 to 1.7 s, three times on one PC, and `command` asks again for 8 s meanwhile. A bigger model may take longer, so
  the 30 seconds double up to 5 minutes until it makes a clip.
- Replies, how long may one take? 5 seconds with Haiku. On 2026-12-22, 90 replies took 1.0 s (median) and 1.3 s (longest),
  streamed or not, on one PC within a minute. A busy hour may be slower, so the limit is about four times the longest.
  Sonnet and Opus keep 20 seconds, which is reasoned and not measured. `cargo run -p pulse-agents --example reply_times`
  measures the model in `pulse.toml`, and the log has the time of each call.
- Replies, how long with a lookup in the memory? 10 seconds with Haiku for both calls. On 2026-12-22, 150 questions were asked
  with Haiku, 8 at a time, some with a lookup. 149 were answered in 1.4 s (median), 2.7 s (90% of them) and 4.9 s (longest).
  One was given up on at 5 s, which was then the limit for both calls together. The first call still has 5 seconds.
- Memory, are the recaps in it the ones she says aloud? No. The same call also writes a note to herself, so it costs little
  more, and the spoken recap stays about chat.
- Memory, does she remember what the host told her when captions are off? No, only her answers. She could tell viewers.
- Memory, what if a moderator removes a message after its recap was made? The notes made from it go, for as long as the hub runs.
  The files do not say who was behind a note, because no viewer is remembered.
- Memory, whose days are the dates? The PC's, and a day begins at 5 in the morning, so that a stream after midnight is in one file.
  `day_ends` moves that. With an hour after noon most of a day is on the date on which it ends, so it has that one.
- Memory, how is it measured? `cargo run -p pulse-agents --example memory_eval` asks 45 questions about a made-up memory, three
  times each, and says how many answers are right. With `--trial` it calls no model. A paid run costs about $0.03 with Haiku
  (calculated), and stops before $0.12.
- Memory, why is a note dropped that mixes the host's words with one viewer's? Nobody can tell which half is the viewer's.
- Memory, which raids are kept? From 5 viewers on. Nobody asks later about a smaller one.
- Memory, when is a day tidied up? When it ends or at the next start, not after some hours without a note, because a
  pause is not the end of a stream. A full day is tidied at 40 notes, and gets its headline later.
- Memory, does `!tidy` end the day? No. Notes of a stream that goes on belong to the same day, and a day has one headline.
- Memory, can `!tidy` be repeated? Only after four new notes, because each time is paid for and makes the notes shorter. After a
  restart once more. A call that cost nothing, or that met a file that changed, may be asked for again at once.
- Memory, who tidies up? Sonnet, because what it drops is gone. It is one call for each day with streams.
- Memory, what if a day was paid for and the answer is no use? It gets its own notes as a headline, and is not paid for again. A
  day of small talk may end like this. A full day has one more turn when it is over.
- Memory, what if the files change while a day is tidied? The answer is thrown away, and Pulse tries again an hour later.
- Memory, may chat tell them who somebody is? No. A note from chat about a real name, an address or a phone number is neither
  kept nor used, and they are told not to repeat such things as a rumour either. What the host wrote by hand is up to the host.
- Memory, how good is it? On 2026-12-22 `memory_eval` asked Haiku about a made-up memory, in three paid runs. What is in the
  memory was right in 59 of 93 answers before (63%), in 85 of 92 with recall (92%), and in 83 of 93 (89%) with the rule
  against made-up endings. Each number is by the rules of its own run. The rules were corrected after the answers were seen.
  By those, the same answers have 53 of 93 (57%), 89 of 92 (97%) and 90 of 93 (97%), and 12, 6 and 6 made up. Later changes
  have no paid run.
- Memory, how do they know how far back it goes? Each request has the first day with notes. Before, they took the first day in
  the list of the last seven for it.
- Memory, may they add how something ended, or why? Only if a note says so. A note says how things were when it was written.
  In a paid run, all three answers about a broken mic added that it was fixed. Jokes about what is there stay.
- Memory, what if nobody told them about the host's plans or schedule? They say that they do not know. One made up the days
  of the streams, three times out of three, so the rules say it with every answer.
- Memory, when does Pulse look something up by itself? When the question names a day in the past, or says something like
  "remember when" or "la última vez". A persona that is not sure may look once with a tool.
- Memory, does "on Tuesday" mean the last one? Yes, and on a Tuesday the one a week ago. "Next Tuesday" is no question about before.
- Memory, what if there is too little left under `max_usd` for a second call? She answers without looking anything up.
- Memory, does "remember that time we lost?" keep something? No. What goes on with a time, a day or a game, or ends with a
  question mark, is a question. She says it back only as "I will remember that".
- Memory, what does `!forget` with a day delete? The file of that day, and the newest job if it ended then. For today also what was
  said on this stream. `!forget` with any other words deletes nothing. Before, it deleted everything.
- Memory, is a note written twice? Not if four fifths of its words are the same and its numbers are.
- Memory, does a quiet stream leave a trace? What Pulse sees itself always does. The rest needs a recap, and so `min_messages` new messages.
- Memory, do all personas and the huddles use it? Yes, all personas share one (owner's choice).
- Memory, what of a session or a task is in it? The goal and the line she said at its end, as one note. The report is not.
- Memory, do they know of a session or a task that is still running? Yes (owner's choice), without a setting, and also without `[digest]`.
- Memory, does she reflect on it unasked? No, only when somebody asks her. A line of her own would be a paid call that nobody
  asked for.
- Memory, does `!forget` cover a session under way? No. It ends later, and viewers hear of it then.
- Desk, is it on by default? No, `[desk]` turns it on, because it puts viewers' words over the game in a new place.
- Desk, does what the host says get a window? No. Captions already show it, and the scene is about viewers.
- Desk, what does it show with Haiku? Mostly "thinking", because an answer takes about a second. The window stays while she speaks.
- Desk, does the cursor wait for the message? 0.3 seconds, because the wall draws every 0.2. After that it goes without it.
- Desk, from when does the cooldown count? From the end of a window, also if a moderator or a failed answer ended it.
- Hints, when is chat active? When two people wrote in the last five minutes. A vote needs its `min_voters`, but one viewer is
  enough to use a hint. Two, because the host or a bot alone is not a chat.
- Hints, does she say them? No. They would hold the mouth, and a voice may cost something.
- Hints, do they mention subs? No. `[events]` reacts to them, but asking for money is the host's to decide.
- Hints, how long does one stay? 20 seconds, which is time to read it twice.
- Settings, why at most 8 chat lines? More do not fit in the area when they are long. Why 10 seconds or more between reads?
  The mouth takes one read in 10 seconds, so a shorter gap would only lose lines.
- Settings, why none for `[backstage]`? Its look is the theme's.
- Languages, in which one is the card of a session or a task? That of `main`, like the card of a vote, also when somebody else tells of it.
- Languages, who decides the one of the result of a session? Whoever tells of it, so the agent is asked for its `ON STREAM:` line in that one.
  A task has only the title on GitHub, and that is the owner's repository, so nothing asks for its language.
- Sessions, which words may be misheard? "Session" by two letters, also cut in two, and an agent's name by one letter more, as
  whisper wrote "codera". It needs the name, so talk about a session is still talk.
- Sessions, what if the host says only an agent's name and nobody asked? She asks who and what, which costs nothing.
- GitHub, does a base branch without protection stop a job? No, she warns once. Not every plan has protection for private
  repositories.
- GitHub, which rules count as protection? Classic protection, or a ruleset that asks for a pull request or restricts updates.
- Demo, does it read `pulse.toml`? Yes, for the address and the look only, because the owner wants to see their own personas and theme.
  `Config::demo` names the few tables that it keeps, so a table that is added later stays out until somebody puts it in.
- Demo, why does chat vote only on the weather? A vote on the theme would replace the look that the owner wants to judge.
- Demo, why does the job not come from the runner? The runner would start a real one. The demo uses the code that draws it.
