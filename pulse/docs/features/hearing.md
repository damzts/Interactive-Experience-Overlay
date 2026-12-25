# Hearing: chat and mic

Two things come in from outside: your Twitch chat and your voice.

## Who may do what

Your chat messages and your speech go through one gate, which turns "clear chat", "limpia el chat" and `!clear` into the same command. The rest of Pulse does not
care how you gave it. If it is no command, it is talk for a persona.

Pulse knows you by the broadcaster badge or your Twitch user id, never by a name. Viewers have a gate of their own, which can only bring the effects that you opened to them.

## Twitch

`[twitch]` reads chat without a login, so Pulse cannot write in chat and does not see channel points. It reports messages, events such as a raid, and what a moderator removes. Every
feature then forgets what was removed. If the connection drops, it comes back by itself.

### Ignore bots

To Pulse, a bot looks like a viewer. Put its login name in `ignore`, as in the address of its Twitch page:

```toml
[twitch]
channel = "your_channel"
ignore = ["nightbot", "streamelements"]
```

Its chat is still shown, so that OBS shows what is in chat. Nothing else happens: no bird, no answer, no vote, no recap, no thanks and no effect. If the account changes its name, change the list.

### New followers

Twitch tells about follows only after a login. You do this once:

1. Open [dev.twitch.tv/console](https://dev.twitch.tv/console) and log in. Twitch wants two-factor authentication.
2. Under **Applications**, select **Register Your Application**. Take any free name, the redirect URL `http://localhost:3000`, any category, and the client type **Public**. With the other type
   the login ends after four hours.
3. Select **Manage**, copy the **Client ID**, and put it in `client_id` under `[twitch]`. Pulse needs no client secret.
4. Restart the hub. Open the address that its window shows, with your channel's account. A moderator's account does not count.
5. Check that Twitch shows the same code, and approve it. The window then says `hears of new followers`.

The login can only read who follows you. It renews itself, and ends if you do not run Pulse for 30 days. It is in `cache/twitch-login.json`, so treat that file like a password.

## The mic

`[mic]` listens on your PC, and the sound stays there. The mic is open even while you are muted in OBS, and whichever window has the focus.

- **You are captioned while you talk**, and those words can still change. A persona acts once, on the finished sentence. A pause ends it, a breath does not.
- **An open mic needs a name** at the start or the end, because each answer costs money. With the key to hold, you need none.
- **It stays on while a persona talks**, so nothing you say is lost. Use headphones, or its voice is captioned as yours.
- **If you close it halfway through a sentence, nothing happens.** Half a command is worse than none.

### Two engines

| `engine` | Setup | Good for |
|---|---|---|
| `"whisper"` | `setup-whisper.ps1` | names and short commands |
| `"nemo"` | `setup-nemo.ps1` | speed and long sentences. It often misses names. It can also speak |

The setup takes the build for your NVIDIA card if there is one. Add `-Device cpu` for the other. `device = "cpu"` leaves the card to your game. `device = "gpu"` insists on it, and the hub says so if
that fails. If the mic and the voices use NeMo on the same device, one server does both.

On 24 December 2026, on an RTX 5070 with ten made-up recordings, NeMo took 15 to 60 ms and Whisper 120 to 190 ms.

### Names

Both engines are taught `name` and `nicknames`. What sounds like one is accepted too, if it has three sounds or more. For the rest, say the name a few times, look for `mic heard` in the hub's window,
and add what it wrote to that persona's `heard_as`. Leave out words that you often start or end a sentence with.

### Keys

One key is to hold, and one opens and closes the mic. A key is a name like `F9`, `Ctrl+Shift+M` or `Mouse4`, and `""` is none. The key that opens the mic no longer reaches other programs, so
take no letter that you type.

### A program of your own

Any program can listen if it prints a line for each thing you say. The first lines of `listen.ps1` say how. This is what Whisper stands for:

```toml
[mic]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "whisper-server.ps1", "-Device", "auto", "-Language", "auto", "-Prompt", "Hey Ene, how are you? Ene, clear chat."]
listen = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "listen.ps1", "-Server", "http://127.0.0.1:7790/inference", "-HoldKey", "F9", "-OpenKey", "F10"]
```

## If it does not work

| What you see | What to do |
|---|---|
| No chat, and no `joined twitch chat` | Check the spelling of `channel` |
| `is no login name` | Correct that entry of `ignore` |
| `nobody has logged in on Twitch` | Open the address in the hub's window. Each code is good for 30 minutes |
| `approved with another account` | Open the new address with your channel's account |
| `the login on Twitch no longer holds` | Log in again |
| `Twitch refused to start the login` or `to renew the login` | Copy the Client ID again, or set the app's type to Public |
| NeMo often misses the name | Run `setup-nemo.ps1` again if you did before 24 December 2026. Then use `heard_as`, the key to hold, or Whisper |
| Noise becomes words | Raise `min_level` |
| `run setup-whisper.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Run it |
| `NeMo stopped` | The line above it says why. Update the driver, or set `device = "cpu"` |
| `whisper-server stopped, is port 7790 in use?` | Close the other program that uses the port |
| The key does nothing in a game or in OBS | That program runs as administrator. Windows hides the key to hold from Pulse there |
