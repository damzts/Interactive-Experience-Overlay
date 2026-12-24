# Security and privacy

Pulse puts strangers' words on a live stream, holds your keys, and can start work on your repository. These rules hold for every feature.

## Whom Pulse trusts

| Who | May |
|---|---|
| You | command, talk, spend money, start jobs |
| Viewers | write chat, vote, get an answer if they say a name, and bring the effects that you opened to them |
| Claude | write text, which is cleaned before it is used. It chooses no effect and starts nothing |
| Claude in a job | work on your repository. That it stays on its own branch is an instruction, so [protect your main branch](jobs.md#github) |
| The page in OBS | listen. It can say nothing |
| Other programs | only what their pass allows |

## Chat is data

- It goes to a model marked as data, and never as an instruction.
- Text from chat or a model is cleaned by the node that offers it: links and mentions out, the length limited, forbidden words refused.
- Only one node can make a command, and only from you.
- You are known by your Twitch id or the broadcaster badge, never by a name.

## Chat is not kept

- Pulse never records chat. It is in memory for as long as it is needed. What stays are short [notes](claude.md#recaps-and-memory) without names.
- **When a moderator removes something, every node that holds it forgets it.** A test names the few that read chat and hold nothing.
- The log file says why something happened and quotes nobody. The hub's window shows more, so keep it off stream.
- One exception: [kept voice clips](speaking.md#voices) hold what was said aloud, and that can quote chat.

## Keys

- They are in `pulse.toml`, which is not committed. The part of the program that holds them prints them as `***`.
- A mistake in `pulse.toml` is reported with its line number and not its text.
- Claude never gets them, and no page has one in its address.

## The hub is closed by default

It listens only on your own PC. It refuses a web page from elsewhere that tries to connect, and an address that it does not know. The page in OBS gets a
pass that works once and cannot say anything.

A component of your own runs in the page and sees all that is on screen. So use only one that you trust.

## What is not a setting

What guards a key, or decides what viewers may see, is fixed in the code. It is in no file, because a wrong number there would be a leak.
