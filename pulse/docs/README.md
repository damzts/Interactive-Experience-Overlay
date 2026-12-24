# Pulse

Pulse puts characters on your stream who take part in it. They hear you, read your Twitch chat, answer both, and speak. Claude writes what
they answer, and can also do jobs on your GitHub repository while you stream.

It runs on your PC. OBS shows it as a web page over your game.

**In one sentence, for others:** Pulse is a loop between a streamer, a live audience and an AI, with characters who are the face and the voice of it.

## Two ways to read this

**You want to use it.** [Start here](user/start.md), then turn on one thing at a time from [all features](user/features.md). If something is wrong, there is
[a page for that](user/trouble.md).

**You want to understand or change it.** Read [the big picture](developer/big-picture.md). It takes a few minutes and explains the five ideas behind
everything else.

## Who does what

| From | To | How |
|---|---|---|
| You | the personas | Your mic, or a `!command` in chat. Nobody else can give commands |
| Viewers | the personas | Chat. They say a name to get an answer |
| Viewers | the picture | Votes, and effects that you open to them |
| The personas | viewers | One line at a time, with a caption, a picture and a voice |
| The personas | each other | A huddle about something that happened |
| You | Claude | Questions, recaps, and jobs on GitHub |
| Claude | you and viewers | A persona says what it wrote. It never speaks by itself |

## What it costs

The overlay, the personas, their voices, your mic, votes and thanks are free and run on your PC. Answers, recaps, huddles and sessions use a Claude API key and
[cost money](user/claude.md), each with a limit. Tasks use your Claude subscription.
