# Trust

Pulse puts strangers' words on a live stream, holds your keys, and can start work on your repository. So it matters who may do what.

| Who | May |
|---|---|
| You | command, talk, spend money, start jobs |
| Viewers | write chat, vote, get an answer if they say a name, and bring the effects that you opened to them |
| Claude | write text, which is cleaned before it is used. It chooses no effect and starts nothing |
| Claude in a job | work on your repository |
| The page in OBS | listen. It can say nothing |
| Your rules | use the commands and say what you wrote in them. No job, and no words of a viewer in a command |
| Other programs | only what their pass allows |

A pass guards the hub and not your PC. A program that the hub starts can do there what any program of yours can, so run only what you trust.

## Chat is data

Chat goes to a model marked as data and never as an instruction. What comes back is cleaned: links and mentions out, the length limited, forbidden words refused.

What Claude is told is in `prompts.toml`, and you can change it. The cleaning is in the code, and no text turns it off.

That is a filter, and filters can fail. So the real protection is that nothing important hangs on it. Outside a job, Claude can only write text. If a viewer
talks it into something, the result is a strange sentence, and not a command.

## From words to work

A job changes your repository, so it is guarded more than the rest:

- **Only you can ask for one.** You type it in your chat. Nothing that is said aloud or by a viewer can start one.
- **Issues are written by strangers.** So Claude gets only an issue that you wrote and nobody else edited. If GitHub does not say, it counts as no.
- **Your files go only if you name them.** Pulse refuses one that has a key of yours in it, and its own.
- **An instruction is no lock.** Claude is told not to merge, but the token could do more. Only GitHub's own rules protect your main branch.

`!cancel` stops a session at any time. A task you stop on its own page.

## Nothing is kept

- Chat stays in memory only for as long as it is needed.
- **When a moderator removes something, every node that holds it forgets it.** A test names the few that read chat and hold nothing.
- **A program of yours has to do the same**, if it hears chat. The hub cannot look into it.
- The log says why something happened and quotes nobody. `--watch` tells what was said only for a topic that you name, and only in the window.
- One exception: kept voice clips hold what was said aloud, and that can quote chat.

## Keys and doors

- Keys are only in `pulse.toml`, which is not committed. Claude never gets them. A mistake in that file is reported with its line number and not its text.
- The hub listens only on your own PC, unless you change `bind`, and refuses web pages from elsewhere.
- What guards a key, or decides what viewers may see, is fixed in the code. A wrong number in a settings file would be a leak.
